//! Generated cover-thumbnail cache governance.
//!
//! Thumbnails live under `<data>/covers/thumbs/<side>/<key>.png`. They are
//! pure derivatives of original artwork and can be regenerated on demand.
//! Two LRU layers bound their cost:
//!
//! - Disk: default capacity 64 MiB, eviction starts at 3/4 of capacity
//!   (48 MiB) and removes least-recently-used files down to 5/8 (40 MiB).
//!   Recency is the file's modified time, refreshed when the thumbnail is
//!   served (throttled).
//! - Memory: encoded PNG bytes, default capacity 16 MiB, evicting the least
//!   recently used entries down to 8 MiB once the capacity is exceeded. The
//!   bytes are served to `Image` views through `bern::files::serve`, so those
//!   requests decode in memory without reading the disk again.
//!
//! Original covers under `<data>/covers/` are never touched here.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};
use std::time::{Duration, SystemTime};

/// Default disk capacity of generated thumbnails, in megabytes.
pub(crate) const DEFAULT_LIMIT_MB: u64 = 64;
const DEFAULT_LIMIT_BYTES: u64 = DEFAULT_LIMIT_MB * 1024 * 1024;
/// Disk eviction starts at 3/4 of the capacity (48 MiB for the 64 MiB default).
const TRIGGER_NUM: u64 = 3;
const TRIGGER_DEN: u64 = 4;
/// One eviction pass leaves 5/8 of the capacity (40 MiB for the 64 MiB default).
const TARGET_NUM: u64 = 5;
const TARGET_DEN: u64 = 8;
/// In-memory encoded thumbnail cache, with its low-water mark after cleanup.
const MEMORY_LIMIT_BYTES: usize = 16 * 1024 * 1024;
const MEMORY_LOW_WATER_BYTES: usize = 8 * 1024 * 1024;
/// A served thumbnail is refreshed at most once per interval so UI rebuilds do
/// not write file metadata on every event.
const ACCESS_REFRESH: Duration = Duration::from_secs(60);
/// URL scheme used to hand encoded thumbnails to the engine's `Image` views.
const THUMB_SCHEME: &str = "lilt-thumb";

/// Eviction takes the write side; serving a thumbnail takes the read side so
/// the file cannot be evicted between the existence check and the touch.
static TRIM_LOCK: RwLock<()> = RwLock::new(());
/// User-selected disk capacity (also overridable by
/// `LILT_THUMB_CACHE_LIMIT_MB` for isolated tests and advanced setups).
static SETTING_LIMIT_BYTES: AtomicU64 = AtomicU64::new(DEFAULT_LIMIT_BYTES);

pub(crate) fn set_limit_bytes(bytes: u64) {
    SETTING_LIMIT_BYTES.store(bytes.max(1024 * 1024), Ordering::Relaxed);
}

/// Total size budget for generated thumbnails. `LILT_THUMB_CACHE_LIMIT_MB`
/// overrides the user setting with a positive whole number of megabytes.
pub(crate) fn limit_bytes() -> u64 {
    std::env::var("LILT_THUMB_CACHE_LIMIT_MB")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|mb| *mb > 0)
        .map(|mb| mb.saturating_mul(1024 * 1024))
        .unwrap_or_else(|| SETTING_LIMIT_BYTES.load(Ordering::Relaxed))
}

/// Size at which the disk cache starts evicting (3/4 of the capacity).
pub(crate) fn trigger_bytes(limit_bytes: u64) -> u64 {
    limit_bytes.saturating_mul(TRIGGER_NUM) / TRIGGER_DEN
}

/// Size an eviction pass aims for (5/8 of the capacity).
pub(crate) fn target_bytes(limit_bytes: u64) -> u64 {
    limit_bytes.saturating_mul(TARGET_NUM) / TARGET_DEN
}

fn lock_trim_read() -> std::sync::RwLockReadGuard<'static, ()> {
    TRIM_LOCK
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_trim_write() -> std::sync::RwLockWriteGuard<'static, ()> {
    TRIM_LOCK
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_memory() -> MutexGuard<'static, MemoryCache> {
    MEMORY_CACHE
        .get_or_init(|| Mutex::new(MemoryCache::default()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Refresh a thumbnail's modification time (its LRU timestamp). Returns false
/// when the file is missing. The caller holds the trim read lock.
fn touch_locked(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let now = SystemTime::now();
    let fresh = meta
        .modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age < ACCESS_REFRESH);
    if !fresh && let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(now);
    }
    true
}

/// Serve a thumbnail's disk path if it exists, marking it recently used.
/// Returns the same path so callers can pass it straight to the UI.
pub(crate) fn serve(path: &Path) -> Option<PathBuf> {
    let _guard = lock_trim_read();
    if !touch_locked(path) {
        return None;
    }
    Some(path.to_path_buf())
}

/// Forget every generated thumbnail derived from one original cover key and
/// drop its in-memory copies. Used when the online original cache evicts a
/// file, so a later miss is visible instead of being masked by a stale thumb.
pub(crate) fn forget_original(thumb_root: &Path, key: &str) {
    if !valid_key(key) {
        return;
    }
    let Ok(entries) = fs::read_dir(thumb_root) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(side) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let path = entry.path().join(format!("{key}.png"));
        let _ = fs::remove_file(&path);
        memory_remove(&served_url(side, key));
    }
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 200
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Stable in-memory URL for one generated thumbnail.
pub(crate) fn served_url(side: u32, key: &str) -> String {
    format!("{THUMB_SCHEME}:{side}/{key}")
}

fn parse_served(url: &str) -> Option<(u32, &str)> {
    let rest = url.strip_prefix(THUMB_SCHEME)?.strip_prefix(':')?;
    let (side, key) = rest.split_once('/')?;
    let side: u32 = side.parse().ok()?;
    valid_key(key).then_some((side, key))
}

/// The served URL for a thumbnail path under `root`, or None when `path` is
/// not a generated thumbnail (for example an original cover).
pub(crate) fn served_url_for_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = relative.components();
    let side: u32 = parts.next()?.as_os_str().to_str()?.parse().ok()?;
    let file = parts.next()?.as_os_str().to_str()?;
    if parts.next().is_some() {
        return None;
    }
    let key = file.strip_suffix(".png")?;
    valid_key(key).then(|| served_url(side, key))
}

struct MemoryEntry {
    bytes: Arc<[u8]>,
    last_used: u64,
}

/// LRU cache of encoded thumbnail bytes. Kept separate from the backend state
/// so memory budget and eviction do not depend on the engine's own picture
/// caches.
#[derive(Default)]
struct MemoryCache {
    entries: HashMap<String, MemoryEntry>,
    total_bytes: usize,
    tick: u64,
}

impl MemoryCache {
    fn get(&mut self, key: &str) -> Option<Arc<[u8]>> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(key)?;
        entry.last_used = tick;
        Some(Arc::clone(&entry.bytes))
    }

    fn insert(&mut self, key: String, bytes: Arc<[u8]>, limit: usize, low_water: usize) {
        let size = bytes.len();
        if size == 0 || size > limit || low_water > limit {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        let protected = key.clone();
        if let Some(previous) = self.entries.insert(
            key,
            MemoryEntry {
                bytes,
                last_used: self.tick,
            },
        ) {
            self.total_bytes = self.total_bytes.saturating_sub(previous.bytes.len());
        }
        self.total_bytes = self.total_bytes.saturating_add(size);
        if self.total_bytes <= limit {
            return;
        }
        // Drop the least recently used entries down to the low-water mark.
        // The entry just inserted/served stays, so one large thumbnail cannot
        // evict itself and force an immediate decode again.
        while self.total_bytes > low_water {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(key, _)| key.as_str() != protected)
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes.len());
            }
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(entry) = self.entries.remove(key) {
            self.total_bytes = self.total_bytes.saturating_sub(entry.bytes.len());
        }
    }
}

static MEMORY_CACHE: OnceLock<Mutex<MemoryCache>> = OnceLock::new();

fn memory_get(key: &str) -> Option<Arc<[u8]>> {
    lock_memory().get(key)
}

fn memory_insert(key: String, bytes: Arc<[u8]>) {
    lock_memory().insert(key, bytes, MEMORY_LIMIT_BYTES, MEMORY_LOW_WATER_BYTES);
}

fn memory_remove(key: &str) {
    lock_memory().remove(key);
}

/// Remember freshly encoded thumbnail bytes so the first UI request does not
/// read them back from disk.
pub(crate) fn remember(side: u32, key: &str, bytes: Vec<u8>) {
    if valid_key(key) {
        let bytes: Arc<[u8]> = Arc::from(bytes);
        memory_insert(served_url(side, key), bytes);
    }
}

/// Read one served thumbnail: the memory copy first, then the disk file
/// (populating memory for the next request). The disk LRU timestamp is
/// refreshed either way.
fn served_bytes(root: &Path, url: &str) -> io::Result<Arc<[u8]>> {
    let (side, key) = parse_served(url)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid thumbnail url"))?;
    let normalized = served_url(side, key);
    let path = root.join(side.to_string()).join(format!("{key}.png"));
    if let Some(bytes) = memory_get(&normalized) {
        let _guard = lock_trim_read();
        let _ = touch_locked(&path);
        return Ok(bytes);
    }
    let bytes = {
        let _guard = lock_trim_read();
        if !touch_locked(&path) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "thumbnail not found",
            ));
        }
        fs::read(&path).map_err(|error| io::Error::new(io::ErrorKind::NotFound, error))?
    };
    let bytes: Arc<[u8]> = Arc::from(bytes);
    memory_insert(normalized, Arc::clone(&bytes));
    Ok(bytes)
}

/// Install the `lilt-thumb:` URL scheme so `Image(source:)` views receive
/// thumbnail bytes straight from the memory cache (or the disk file on first
/// use), decoded in memory by the engine.
pub(crate) fn install_served(root: PathBuf) {
    bern::files::serve(THUMB_SCHEME, move |url| {
        served_bytes(&root, url).map(|bytes| Box::new(Cursor::new(bytes)) as Box<dyn Read + Send>)
    });
}

struct ThumbFile {
    path: PathBuf,
    modified: SystemTime,
    bytes: u64,
}

fn collect_thumbnails(dir: &Path, out: &mut Vec<ThumbFile>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            collect_thumbnails(&path, out);
            continue;
        }
        if !file_type.is_file() || path.extension() != Some(OsStr::new("png")) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        out.push(ThumbFile {
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            bytes: meta.len(),
            path,
        });
    }
}

/// Evict least-recently-used thumbnails under `root`. Nothing happens until
/// the total exceeds 3/4 of `limit_bytes`; then files are removed oldest first
/// until the total reaches 5/8 of the limit. Returns the bytes removed.
///
/// The most recently modified file is never evicted, so one thumbnail larger
/// than a deliberately tiny limit cannot cause a regenerate/evict loop. Disk
/// eviction also drops the same entry from the memory cache.
pub(crate) fn trim(root: &Path, limit_bytes: u64) -> u64 {
    let _guard = lock_trim_write();
    let mut files = Vec::new();
    collect_thumbnails(root, &mut files);
    let total: u64 = files.iter().map(|file| file.bytes).sum();
    let trigger = trigger_bytes(limit_bytes);
    if total <= trigger {
        return 0;
    }
    files.sort_by(|a, b| {
        a.modified
            .cmp(&b.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    let target = target_bytes(limit_bytes);
    let newest = files.last().map(|file| file.path.clone());
    let mut remaining = total;
    let mut removed = 0u64;
    for file in files {
        if remaining <= target {
            break;
        }
        if Some(&file.path) == newest.as_ref() {
            continue;
        }
        if fs::remove_file(&file.path).is_ok() {
            remaining = remaining.saturating_sub(file.bytes);
            removed = removed.saturating_add(file.bytes);
            if let Some(url) = served_url_for_path(root, &file.path) {
                memory_remove(&url);
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn temp_outer(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "lilt-thumb-cache-{}-{nanos}-{label}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn set_mtime(path: &Path, modified: SystemTime) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(modified).unwrap();
    }

    fn write_thumb(root: &Path, side: u32, key: &str, bytes: usize, age_secs: u64) -> PathBuf {
        let dir = root.join(side.to_string());
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{key}.png"));
        fs::write(&path, vec![7u8; bytes]).unwrap();
        set_mtime(&path, SystemTime::now() - Duration::from_secs(age_secs));
        path
    }

    fn bytes(size: usize, fill: u8) -> Arc<[u8]> {
        Arc::from(vec![fill; size])
    }

    #[test]
    fn disk_policy_uses_the_agreed_trigger_and_target() {
        let limit = 64 * 1024 * 1024;
        assert_eq!(trigger_bytes(limit), 48 * 1024 * 1024);
        assert_eq!(target_bytes(limit), 40 * 1024 * 1024);
        let small = 32 * 1024 * 1024;
        assert_eq!(trigger_bytes(small), 24 * 1024 * 1024);
        assert_eq!(target_bytes(small), 20 * 1024 * 1024);
    }

    #[test]
    fn trim_evicts_oldest_thumbnails_across_tiers_until_target() {
        let outer = temp_outer("evict");
        let root = outer.join("thumbs");
        let oldest = write_thumb(&root, 384, "oldest", 400, 300);
        let middle = write_thumb(&root, 768, "middle", 400, 200);
        let newest = write_thumb(&root, 384, "newest", 400, 10);
        let original = outer.join("original.png");
        fs::write(&original, vec![1u8; 400]).unwrap();
        let note = root.join("notes.txt");
        fs::write(&note, vec![2u8; 400]).unwrap();

        // 1200 bytes total, limit 1000 -> trigger 750, target 625: evict the
        // two oldest files, keeping the newest.
        assert_eq!(trim(&root, 1000), 800);
        assert!(!oldest.exists());
        assert!(!middle.exists());
        assert!(newest.exists());
        assert!(original.exists(), "original covers are outside the cache");
        assert!(note.exists(), "non-PNG files are not thumbnails");
        // Already under the trigger: nothing else is removed.
        assert_eq!(trim(&root, 1000), 0);
        assert!(newest.exists());
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn trim_does_nothing_until_the_trigger_is_exceeded() {
        let outer = temp_outer("trigger");
        let root = outer.join("thumbs");
        let older = write_thumb(&root, 384, "older", 350, 200);
        let newer = write_thumb(&root, 384, "newer", 350, 100);
        // 700 bytes, limit 1000 -> trigger 750: below the trigger.
        assert_eq!(trim(&root, 1000), 0);
        assert!(older.exists() && newer.exists());
        let added = write_thumb(&root, 384, "added", 100, 5);
        // 800 bytes now exceeds the trigger: evict down to 625 or less.
        assert_eq!(trim(&root, 1000), 350);
        assert!(!older.exists());
        assert!(newer.exists() && added.exists());
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn serving_a_thumbnail_refreshes_its_disk_lru_timestamp() {
        let outer = temp_outer("touch-order");
        let root = outer.join("thumbs");
        let used = write_thumb(&root, 384, "used", 400, 300);
        let stale = write_thumb(&root, 384, "stale", 400, 200);

        assert!(serve(&used).is_some());
        let touched_at = fs::metadata(&used).unwrap().modified().unwrap();
        assert!(touched_at > SystemTime::now() - Duration::from_secs(60));

        // 800 bytes, limit 1000 -> trigger 750, target 625: the untouched file
        // is the least recently used one now and gets evicted.
        assert_eq!(trim(&root, 1000), 400);
        assert!(used.exists());
        assert!(!stale.exists());
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn touch_does_not_rewrite_recently_used_thumbnails() {
        let outer = temp_outer("touch-throttle");
        let root = outer.join("thumbs");
        let path = write_thumb(&root, 768, "recent", 128, 10);
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        assert!(serve(&path).is_some());
        let after = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(before, after);
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn serving_a_missing_thumbnail_returns_none() {
        let outer = temp_outer("missing-thumb");
        assert!(serve(&outer.join("absent.png")).is_none());
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn trim_never_evicts_the_newest_thumbnail() {
        let outer = temp_outer("newest");
        let root = outer.join("thumbs");
        let only = write_thumb(&root, 768, "oversized", 400, 5);
        assert_eq!(trim(&root, 100), 0);
        assert!(only.exists());
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn trim_handles_missing_root_and_empty_cache() {
        let outer = temp_outer("missing");
        assert_eq!(trim(&outer.join("does-not-exist"), 100), 0);
        let _ = fs::remove_dir_all(&outer);
    }

    #[test]
    fn memory_cache_evicts_lru_entries_down_to_low_water() {
        let mut cache = MemoryCache::default();
        cache.insert("a".into(), bytes(40, 1), 120, 80);
        cache.insert("b".into(), bytes(40, 2), 120, 80);
        cache.insert("c".into(), bytes(40, 3), 120, 80);
        assert_eq!(cache.total_bytes, 120);
        // Touch "a" so "b" becomes the least recently used entry.
        assert!(cache.get("a").is_some());
        assert_eq!(cache.get("a").unwrap()[0], 1);
        cache.insert("d".into(), bytes(40, 4), 120, 80);
        assert_eq!(cache.total_bytes, 80);
        assert!(cache.get("a").is_some());
        assert!(cache.get("d").is_some());
        assert!(cache.get("b").is_none());
        assert!(cache.get("c").is_none());
    }

    #[test]
    fn memory_cache_never_evicts_the_entry_just_inserted() {
        let mut cache = MemoryCache::default();
        cache.insert("old".into(), bytes(80, 1), 100, 30);
        cache.insert("new".into(), bytes(80, 2), 100, 30);
        // 160 > 100: the old entry is dropped; "new" stays even though the
        // remaining 80 bytes are above the 30-byte low-water mark.
        assert_eq!(cache.total_bytes, 80);
        assert!(cache.get("new").is_some());
        assert!(cache.get("old").is_none());
    }

    #[test]
    fn memory_cache_ignores_empty_and_oversized_entries() {
        let mut cache = MemoryCache::default();
        cache.insert("empty".into(), bytes(0, 0), 100, 50);
        cache.insert("huge".into(), bytes(101, 1), 100, 50);
        assert_eq!(cache.total_bytes, 0);
        assert!(cache.get("empty").is_none());
        assert!(cache.get("huge").is_none());
    }

    #[test]
    fn served_urls_round_trip_only_for_thumbnail_paths() {
        let root = std::env::temp_dir().join("lilt-thumb-url-root");
        let path = root.join("384").join("abc123_X-y.png");
        let url = served_url_for_path(&root, &path).unwrap();
        assert_eq!(url, "lilt-thumb:384/abc123_X-y");
        assert_eq!(parse_served(&url), Some((384, "abc123_X-y")));
        assert!(served_url_for_path(&root, &root.join("original.jpg")).is_none());
        assert!(served_url_for_path(&root, &root.join("384").join("bad key.png")).is_none());
        assert!(parse_served("lilt-thumb:384/..").is_none());
        assert!(parse_served("other:384/abc").is_none());
    }

    #[test]
    fn served_bytes_use_memory_after_the_first_disk_read() {
        let outer = temp_outer("served-bytes");
        let root = outer.join("thumbs");
        let key = format!(
            "served-{}-{}",
            std::process::id(),
            outer.file_name().unwrap().to_string_lossy()
        );
        let key = key.replace(['.', '-'], "_");
        let path = write_thumb(&root, 384, &key, 37, 5);
        let url = served_url(384, &key);
        let first = served_bytes(&root, &url).expect("disk read");
        assert_eq!(&first[..], &vec![7u8; 37][..]);
        fs::remove_file(&path).unwrap();
        // The memory copy still answers after the disk file is gone.
        let second = served_bytes(&root, &url).expect("memory read");
        assert_eq!(second.len(), 37);
        assert!(served_bytes(&root, "lilt-thumb:384/missing").is_err());
        assert!(served_bytes(&root, "not-a-thumb").is_err());
        memory_remove(&url);
        let _ = fs::remove_dir_all(&outer);
    }
}
