//! Cover artwork cache governance.
//!
//! Every cached cover key is derived from SHA-256 (content for embedded
//! artwork, stable length-prefixed field hashes for online caches), so cache
//! names stay stable across Rust toolchains. This module also keeps a small
//! metadata index for online originals (`key`, `path`, `size`, `last_access`,
//! `state`), enforces a separate LRU budget for online originals (embedded
//! covers are referenced by the scanned library and are only reclaimed as
//! orphans by `plan_embedded_orphans`), and removes legacy 16-hex-keyed
//! online cache files once.
//!
//! The thumbnail cache in `thumb_cache` keeps its own LRU; evicting an online
//! original here also forgets its derived thumbnails.

use crate::thumb_cache;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default disk budget for downloaded online cover originals.
pub(crate) const DEFAULT_ONLINE_LIMIT_MB: u64 = 128;
const INDEX_FILE: &str = "cover-index.json";
const INDEX_VERSION: u32 = 1;
/// Eviction starts at 3/4 of the budget.
const TRIGGER_NUM: u64 = 3;
const TRIGGER_DEN: u64 = 4;
/// One eviction pass leaves 5/8 of the budget.
const TARGET_NUM: u64 = 5;
const TARGET_DEN: u64 = 8;
/// Touching a cover on every snapshot build must not rewrite the index each
/// time; access times are persisted at most once per interval.
const TOUCH_SAVE_INTERVAL_SECS: u64 = 5;
pub(crate) const ORPHAN_LEDGER_FILE: &str = "cover-orphans.json";
const COVER_EXTENSIONS: &[&str] = &["jpg", "png", "webp", "gif", "bmp"];

/// Lowercase hex SHA-256 of `data` (always 64 characters).
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Stable key for a tuple of byte fields. Each part is length-prefixed so
/// `("ab", "c")` and `("a", "bc")` never collide.
pub(crate) fn key_from_parts(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn unix_from_system(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Online cover originals: `online_<id>.jpg`, `online_local_*`,
/// `online_album_*`, `artist_online_*`.
pub(crate) fn is_online_cover_name(name: &str) -> bool {
    name.starts_with("online_") || name.starts_with("artist_online_")
}

/// Files without an online prefix that are embedded-artwork content hashes:
/// `<hex>.<ext>` with either the legacy 16-hex key or the 64-hex SHA-256 key.
pub(crate) fn is_embedded_cover_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    COVER_EXTENSIONS.contains(&ext)
        && (stem.len() == 64 || stem.len() == 16)
        && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Budget for online cover originals. Users can override it with
/// `LILT_ONLINE_COVER_CACHE_LIMIT_MB` (positive whole megabytes).
pub(crate) fn online_limit_bytes() -> u64 {
    std::env::var("LILT_ONLINE_COVER_CACHE_LIMIT_MB")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|mb| *mb > 0)
        .map(|mb| mb.saturating_mul(1024 * 1024))
        .unwrap_or(DEFAULT_ONLINE_LIMIT_MB * 1024 * 1024)
}

pub(crate) fn trigger_bytes(limit_bytes: u64) -> u64 {
    limit_bytes.saturating_mul(TRIGGER_NUM) / TRIGGER_DEN
}

pub(crate) fn target_bytes(limit_bytes: u64) -> u64 {
    limit_bytes.saturating_mul(TARGET_NUM) / TARGET_DEN
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct CoverIndexEntry {
    /// Logical cache key (the file stem, for example `online_local_<sha256>`).
    pub key: String,
    /// File name relative to the covers root.
    pub path: String,
    pub size: u64,
    /// Unix seconds of the last recorded access.
    pub last_access: u64,
    /// `present` for an existing cache file, `evicted` for a removed one.
    pub state: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CoverIndexFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: HashMap<String, CoverIndexEntry>,
}

/// The persisted index of online cover originals plus its in-memory LRU state.
#[derive(Default)]
pub(crate) struct OnlineCovers {
    root: Option<PathBuf>,
    entries: HashMap<String, CoverIndexEntry>,
    dirty: bool,
    last_save: u64,
}

impl OnlineCovers {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn ensure_loaded(&mut self, root: &Path) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        self.root = Some(root.to_path_buf());
        self.entries.clear();
        self.dirty = false;
        let bytes = match fs::read(root.join(INDEX_FILE)) {
            Ok(bytes) => bytes,
            Err(_) => return,
        };
        let file: CoverIndexFile = match serde_json::from_slice(&bytes) {
            Ok(file) => file,
            Err(_) => return,
        };
        for (path, entry) in file.entries {
            // Evicted records are only kept until the next process start; a
            // record whose file is gone is stale metadata.
            if entry.state == "present" {
                self.entries.insert(path, entry);
            }
        }
    }

    /// Reconcile the index with the online originals actually on disk.
    fn sync(&mut self, root: &Path, now: u64) {
        let mut seen: HashSet<String> = HashSet::new();
        if let Ok(read_dir) = fs::read_dir(root) {
            for entry in read_dir.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                if !file_type.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if !is_online_cover_name(&name) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                seen.insert(name.clone());
                let modified = meta.modified().map(unix_from_system).unwrap_or(now);
                let entry = self
                    .entries
                    .entry(name.clone())
                    .or_insert_with(|| CoverIndexEntry {
                        key: file_stem_of(&name),
                        path: name.clone(),
                        size: meta.len(),
                        last_access: modified.min(now).max(1),
                        state: "present".into(),
                    });
                entry.size = meta.len();
                entry.state = "present".into();
                entry.key = file_stem_of(&name);
            }
        }
        self.entries.retain(|path, _| seen.contains(path));
    }

    fn save(&mut self, root: &Path, now: u64, force: bool) {
        if !self.dirty {
            return;
        }
        if !force && now.saturating_sub(self.last_save) < TOUCH_SAVE_INTERVAL_SECS {
            return;
        }
        let file = CoverIndexFile {
            version: INDEX_VERSION,
            entries: self.entries.clone(),
        };
        let Ok(json) = serde_json::to_vec(&file) else {
            return;
        };
        let _ = fs::create_dir_all(root);
        write_atomic_file(&root.join(INDEX_FILE), &json);
        self.dirty = false;
        self.last_save = now;
    }

    /// Record that `path` was used (shown in a snapshot or served).
    pub(crate) fn touch(&mut self, root: &Path, path: &Path, now: u64) {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return;
        };
        if !is_online_cover_name(name) {
            return;
        }
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if !meta.is_file() {
            return;
        }
        self.ensure_loaded(root);
        self.sync(root, now);
        let entry = self
            .entries
            .entry(name.to_string())
            .or_insert_with(|| CoverIndexEntry {
                key: file_stem_of(name),
                path: name.to_string(),
                size: meta.len(),
                last_access: now,
                state: "present".into(),
            });
        entry.last_access = now;
        entry.size = meta.len();
        entry.state = "present".into();
        self.dirty = true;
        self.save(root, now, false);
    }

    /// Record a freshly written online original.
    pub(crate) fn note_saved(&mut self, root: &Path, path: &Path, now: u64) {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return;
        };
        if !is_online_cover_name(name) {
            return;
        }
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        self.ensure_loaded(root);
        self.entries.insert(
            name.to_string(),
            CoverIndexEntry {
                key: file_stem_of(name),
                path: name.to_string(),
                size: meta.len(),
                last_access: now,
                state: "present".into(),
            },
        );
        self.dirty = true;
        self.save(root, now, false);
    }

    /// Evict least-recently-used online originals when the budget trigger is
    /// exceeded. `protected` holds paths referenced by the current view or
    /// playback; they and the most recently used file are never removed.
    pub(crate) fn trim(
        &mut self,
        root: &Path,
        limit_bytes: u64,
        protected: &HashSet<PathBuf>,
        now: u64,
    ) -> u64 {
        self.ensure_loaded(root);
        self.sync(root, now);
        let total: u64 = self.entries.values().map(|entry| entry.size).sum();
        if total <= trigger_bytes(limit_bytes) {
            self.save(root, now, true);
            return 0;
        }
        let protected_names: HashSet<String> = protected
            .iter()
            .filter_map(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .collect();
        let newest = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.state == "present")
            .max_by(|a, b| {
                a.1.last_access
                    .cmp(&b.1.last_access)
                    .then_with(|| a.0.cmp(b.0))
            })
            .map(|(path, _)| path.clone());
        let mut candidates: Vec<(String, u64, u64)> = self
            .entries
            .iter()
            .filter(|(path, entry)| {
                entry.state == "present"
                    && !protected_names.contains(path.as_str())
                    && Some(*path) != newest.as_ref()
            })
            .map(|(path, entry)| (path.clone(), entry.last_access, entry.size))
            .collect();
        candidates.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let target = target_bytes(limit_bytes);
        let mut remaining = total;
        let mut removed = 0u64;
        for (name, _, size) in candidates {
            if remaining <= target {
                break;
            }
            if fs::remove_file(root.join(&name)).is_ok() {
                remaining = remaining.saturating_sub(size);
                removed = removed.saturating_add(size);
                if let Some(entry) = self.entries.get_mut(&name) {
                    entry.state = "evicted".into();
                }
                thumb_cache::forget_original(&root.join("thumbs"), &file_stem_of(&name));
            }
        }
        self.dirty = true;
        self.save(root, now, true);
        removed
    }

    #[cfg(test)]
    pub(crate) fn entries(&self) -> Vec<CoverIndexEntry> {
        self.entries.values().cloned().collect()
    }

    #[cfg(test)]
    pub(crate) fn entry(&self, path: &str) -> Option<&CoverIndexEntry> {
        self.entries.get(path)
    }
}

fn file_stem_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name)
        .to_string()
}

fn write_atomic_file(path: &Path, data: &[u8]) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let temp = parent.join(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    if fs::write(&temp, data).is_err() {
        let _ = fs::remove_file(&temp);
        return false;
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return path.is_file();
    }
    true
}

static ONLINE_COVERS: OnceLock<Mutex<OnlineCovers>> = OnceLock::new();

fn online_lock() -> MutexGuard<'static, OnlineCovers> {
    ONLINE_COVERS
        .get_or_init(|| Mutex::new(OnlineCovers::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Record access to an online cover original (no-op for embedded covers).
pub(crate) fn touch(root: &Path, path: &Path) {
    online_lock().touch(root, path, unix_now());
}

/// Record a freshly saved online cover original.
pub(crate) fn note_saved(root: &Path, path: &Path) {
    online_lock().note_saved(root, path, unix_now());
}

/// Evict online originals over budget, protecting current view/playback files.
pub(crate) fn trim(root: &Path, limit_bytes: u64, protected: &HashSet<PathBuf>) -> u64 {
    online_lock().trim(root, limit_bytes, protected, unix_now())
}

/// Remove legacy 16-hex-keyed online cover/lyric cache files. New keys are
/// 64-hex SHA-256 values, so any 16-hex keyed online file is stale.
pub(crate) fn purge_legacy_online_keys(covers_root: &Path, lyrics_root: &Path) -> usize {
    fn purge_dir(dir: &Path, matcher: impl Fn(&str) -> bool) -> usize {
        let Ok(read_dir) = fs::read_dir(dir) else {
            return 0;
        };
        let mut removed = 0;
        for entry in read_dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !matcher(&name) {
                continue;
            }
            if fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
        removed
    }
    fn legacy_keyed(name: &str) -> bool {
        let Some((stem, ext)) = name.rsplit_once('.') else {
            return false;
        };
        if !COVER_EXTENSIONS.contains(&ext) {
            return false;
        }
        let Some(key) = stem
            .strip_prefix("online_local_")
            .or_else(|| stem.strip_prefix("online_album_"))
            .or_else(|| stem.strip_prefix("artist_online_"))
        else {
            return false;
        };
        key.len() == 16 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
    fn legacy_lyric(name: &str) -> bool {
        let Some(stem) = name.strip_suffix(".json") else {
            return false;
        };
        let Some(key) = stem.strip_prefix("online_local_") else {
            return false;
        };
        key.len() == 16 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
    purge_dir(covers_root, legacy_keyed) + purge_dir(lyrics_root, legacy_lyric)
}

// ---------------------------------------------------------------------------
// Embedded-cover orphan reclamation (P1a)
// ---------------------------------------------------------------------------

pub(crate) fn orphan_ledger_path(covers_root: &Path) -> PathBuf {
    covers_root.join(ORPHAN_LEDGER_FILE)
}

/// First sighting time (unix seconds) of each currently orphaned embedded
/// cover. The file mtime is its creation time, not the orphan age, so the
/// ledger records when the file was first observed without a live reference.
pub(crate) fn load_orphan_ledger(covers_root: &Path) -> BTreeMap<String, u64> {
    fs::read(orphan_ledger_path(covers_root))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BTreeMap<String, u64>>(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn save_orphan_ledger(covers_root: &Path, ledger: &BTreeMap<String, u64>) {
    let Ok(json) = serde_json::to_vec(ledger) else {
        return;
    };
    let _ = fs::create_dir_all(covers_root);
    write_atomic_file(&orphan_ledger_path(covers_root), &json);
}

/// Decide which embedded-cover orphans may be deleted now.
///
/// Only `<hex>.<ext>` files without a live stem in `live_stems` are orphans;
/// online-prefixed files, thumbnails and every other file are never touched.
/// An orphan is deleted once it has been observed continuously for at least
/// `grace_secs` (zero deletes immediately). The returned ledger keeps only
/// orphans still within the grace period.
pub(crate) fn plan_embedded_orphans(
    covers_root: &Path,
    live_stems: &HashSet<String>,
    previous: &BTreeMap<String, u64>,
    now: u64,
    grace_secs: u64,
) -> (Vec<PathBuf>, BTreeMap<String, u64>) {
    let mut orphans: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(read_dir) = fs::read_dir(covers_root) {
        for entry in read_dir.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !is_embedded_cover_name(&name) {
                continue;
            }
            let stem = file_stem_of(&name);
            if live_stems.contains(&stem) {
                continue;
            }
            orphans.push((name, entry.path()));
        }
    }
    orphans.sort_by(|a, b| a.0.cmp(&b.0));
    let mut delete = Vec::new();
    let mut ledger = BTreeMap::new();
    for (name, path) in orphans {
        let first_seen = previous.get(&name).copied().unwrap_or(now);
        if now.saturating_sub(first_seen) >= grace_secs {
            delete.push(path);
        } else {
            ledger.insert(name, first_seen);
        }
    }
    (delete, ledger)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "lilt-cover-cache-{}-{nanos}-{label}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_online(dir: &Path, name: &str, bytes: usize) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, vec![5u8; bytes]).unwrap();
        path
    }

    #[test]
    fn sha256_keys_are_stable_and_known() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(sha256_hex(b"abc").len(), 64);
        assert_ne!(
            key_from_parts(&[b"ab", b"c"]),
            key_from_parts(&[b"a", b"bc"])
        );
        assert_eq!(
            key_from_parts(&[b"artist", b"x"]),
            key_from_parts(&[b"artist", b"x"])
        );
    }

    #[test]
    fn cover_names_classify_online_and_embedded_only() {
        assert!(is_online_cover_name("online_123.jpg"));
        assert!(is_online_cover_name("online_local_abc.jpg"));
        assert!(is_online_cover_name("online_album_abc.png"));
        assert!(is_online_cover_name("artist_online_abc.webp"));
        assert!(!is_online_cover_name("abc123.jpg"));
        assert!(is_embedded_cover_name(&format!("{}.jpg", "a".repeat(64))));
        assert!(is_embedded_cover_name(&format!(
            "{}.png",
            "0123456789abcdef"
        )));
        assert!(is_embedded_cover_name("0123456789abcdef.jpg"));
        assert!(!is_embedded_cover_name("cover-index.json"));
        assert!(!is_embedded_cover_name("online_local_abc.jpg"));
        assert!(!is_embedded_cover_name("abc.jpg"));
        assert!(!is_embedded_cover_name(&format!("{}.txt", "a".repeat(64))));
    }

    #[test]
    fn index_tracks_key_path_size_access_and_cleanup_state() {
        let root = temp_root("index");
        let mut covers = OnlineCovers::new();
        let first = write_online(&root, "online_local_a.jpg", 100);
        let second = write_online(&root, "online_album_b.png", 200);
        covers.touch(&root, &first, 1_000);
        covers.touch(&root, &second, 1_100);
        assert_eq!(covers.entries().len(), 2);
        covers.save(&root, 1_100, true);
        let on_disk: CoverIndexFile =
            serde_json::from_slice(&fs::read(root.join(INDEX_FILE)).unwrap()).unwrap();
        let entry = on_disk.entries.get("online_local_a.jpg").unwrap();
        assert_eq!(entry.key, "online_local_a");
        assert_eq!(entry.path, "online_local_a.jpg");
        assert_eq!(entry.size, 100);
        assert_eq!(entry.last_access, 1_000);
        assert_eq!(entry.state, "present");
        // A fresh store loads the persisted metadata unchanged.
        let mut reloaded = OnlineCovers::new();
        reloaded.touch(&root, &first, 1_050);
        assert_eq!(reloaded.entry("online_local_a.jpg").unwrap().size, 100);
        // Trim marks removed entries as evicted in the persisted index.
        assert!(covers.trim(&root, 320, &HashSet::new(), 1_200) > 0);
        assert!(!first.exists());
        assert!(second.exists());
        let after: CoverIndexFile =
            serde_json::from_slice(&fs::read(root.join(INDEX_FILE)).unwrap()).unwrap();
        assert_eq!(
            after.entries.get("online_local_a.jpg").unwrap().state,
            "evicted"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn trim_evicts_least_recently_used_online_originals_to_target() {
        let root = temp_root("lru");
        let mut covers = OnlineCovers::new();
        let old = write_online(&root, "online_1.jpg", 400);
        let mid = write_online(&root, "online_local_a.jpg", 400);
        let recent = write_online(&root, "online_album_b.jpg", 400);
        let embedded = root.join(format!("{}.jpg", "c".repeat(64)));
        fs::write(&embedded, vec![1u8; 400]).unwrap();
        covers.touch(&root, &old, 100);
        covers.touch(&root, &mid, 200);
        covers.touch(&root, &recent, 300);
        // 1200 online bytes, limit 1000 -> trigger 750, target 625.
        assert_eq!(covers.trim(&root, 1000, &HashSet::new(), 400), 800);
        assert!(!old.exists());
        assert!(!mid.exists());
        assert!(recent.exists());
        assert!(
            embedded.exists(),
            "embedded covers are not online originals"
        );
        // Nothing more until the trigger is exceeded again.
        assert_eq!(covers.trim(&root, 1000, &HashSet::new(), 500), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn trim_keeps_recently_used_and_protected_covers() {
        let root = temp_root("protect");
        let mut covers = OnlineCovers::new();
        let stale = write_online(&root, "online_stale.jpg", 400);
        let used = write_online(&root, "online_used.jpg", 400);
        let protected = write_online(&root, "artist_online_p.png", 400);
        let newest = write_online(&root, "online_new.jpg", 400);
        covers.touch(&root, &stale, 100);
        covers.touch(&root, &used, 200);
        covers.touch(&root, &protected, 50);
        covers.touch(&root, &newest, 300);
        let mut protected_set = HashSet::new();
        protected_set.insert(protected.clone());
        // 1600 online bytes, limit 1000 -> trigger 750, target 625. Only the
        // stale and then the used file may go; protected and newest stay.
        let removed = covers.trim(&root, 1000, &protected_set, 400);
        assert_eq!(removed, 800);
        assert!(!stale.exists());
        assert!(!used.exists());
        assert!(protected.exists());
        assert!(newest.exists());
        // Protected paths are never evicted even when over budget.
        let mut only_protected = HashSet::new();
        only_protected.insert(newest.clone());
        only_protected.insert(protected.clone());
        assert_eq!(covers.trim(&root, 100, &only_protected, 500), 0);
        assert!(protected.exists() && newest.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn evicting_an_original_forgets_its_thumbnails() {
        let root = temp_root("thumbs");
        let mut covers = OnlineCovers::new();
        let old = write_online(&root, "online_local_old.jpg", 400);
        let keep = write_online(&root, "online_local_keep.jpg", 100);
        let thumb_dir = root.join("thumbs").join("384");
        fs::create_dir_all(&thumb_dir).unwrap();
        let thumb = thumb_dir.join("online_local_old.png");
        fs::write(&thumb, b"png").unwrap();
        covers.touch(&root, &old, 10);
        covers.touch(&root, &keep, 20);
        // 500 bytes, limit 400 -> trigger 300, target 250: old evicted.
        assert_eq!(covers.trim(&root, 400, &HashSet::new(), 30), 400);
        assert!(!old.exists());
        assert!(keep.exists());
        assert!(
            !thumb.exists(),
            "derived thumbnails of evicted originals are removed"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn trim_never_evicts_the_most_recently_used_file_and_handles_missing_root() {
        let root = temp_root("newest");
        let mut covers = OnlineCovers::new();
        let only = write_online(&root, "online_only.jpg", 400);
        covers.touch(&root, &only, 10);
        assert_eq!(covers.trim(&root, 10, &HashSet::new(), 20), 0);
        assert!(only.exists());
        let missing = root.join("absent");
        assert_eq!(covers.trim(&missing, 10, &HashSet::new(), 20), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_sixteen_hex_online_keys_are_purged_but_new_keys_and_embedded_stay() {
        let root = temp_root("legacy");
        let covers_root = root.join("covers");
        let lyrics_root = root.join("lyrics");
        fs::create_dir_all(&covers_root).unwrap();
        fs::create_dir_all(&lyrics_root).unwrap();
        let legacy_cover = write_online(&covers_root, "online_local_0123456789abcdef.jpg", 10);
        let legacy_album = write_online(&covers_root, "online_album_0123456789abcdef.png", 10);
        let legacy_avatar = write_online(&covers_root, "artist_online_0123456789abcdef.jpg", 10);
        let new_cover = write_online(
            &covers_root,
            &format!("online_local_{}.jpg", "a".repeat(64)),
            10,
        );
        let embedded = covers_root.join(format!("{}.jpg", "0123456789abcdef"));
        fs::write(&embedded, b"x").unwrap();
        let legacy_lyric = lyrics_root.join("online_local_0123456789abcdef.json");
        let new_lyric = lyrics_root.join(format!("online_local_{}.json", "b".repeat(64)));
        fs::write(&legacy_lyric, b"{}").unwrap();
        fs::write(&new_lyric, b"{}").unwrap();
        assert_eq!(purge_legacy_online_keys(&covers_root, &lyrics_root), 4);
        assert!(!legacy_cover.exists() && !legacy_album.exists() && !legacy_avatar.exists());
        assert!(new_cover.exists());
        assert!(
            embedded.exists(),
            "embedded legacy covers are reclaimed by the orphan ledger"
        );
        assert!(!legacy_lyric.exists());
        assert!(new_lyric.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn embedded_orphans_use_first_seen_ledger_and_never_touch_online_files() {
        let root = temp_root("orphans");
        let live = format!("{}.jpg", "a".repeat(64));
        let live_path = root.join(&live);
        let orphan = format!("{}.jpg", "b".repeat(64));
        let orphan_path = root.join(&orphan);
        let online = write_online(&root, "online_keep.jpg", 10);
        let other = root.join("note.txt");
        fs::write(&live_path, b"live").unwrap();
        fs::write(&orphan_path, b"orphan").unwrap();
        fs::write(&other, b"note").unwrap();
        let mut live_stems = HashSet::new();
        live_stems.insert("a".repeat(64));
        // First sighting only records the orphan; nothing is deleted yet.
        let (delete, ledger) =
            plan_embedded_orphans(&root, &live_stems, &BTreeMap::new(), 1_000, 604_800);
        assert!(delete.is_empty());
        assert_eq!(ledger.get(&orphan).copied(), Some(1_000));
        // One second before the grace period still keeps it.
        let (delete, ledger) =
            plan_embedded_orphans(&root, &live_stems, &ledger, 1_000 + 604_799, 604_800);
        assert!(delete.is_empty());
        // Once the orphan has been observed for the full grace period it goes.
        let (delete, ledger) =
            plan_embedded_orphans(&root, &live_stems, &ledger, 1_000 + 604_800, 604_800);
        assert_eq!(delete, vec![orphan_path.clone()]);
        assert!(ledger.is_empty());
        fs::remove_file(&orphan_path).unwrap();
        // Shared artwork: while any live track references the stem it is not an orphan.
        let shared = format!("{}.jpg", "a".repeat(64));
        let (delete, ledger) = plan_embedded_orphans(&root, &live_stems, &ledger, 10, 0);
        assert!(delete.is_empty());
        assert!(ledger.is_empty());
        assert!(live_path.exists() && online.exists() && other.exists());
        // Zero grace deletes the now-orphaned file immediately, and never the online one.
        live_stems.clear();
        let (delete, _) = plan_embedded_orphans(&root, &live_stems, &ledger, 10, 0);
        assert_eq!(delete, vec![live_path.clone()]);
        assert!(online.exists() && other.exists());
        assert_eq!(shared, live);
        let _ = fs::remove_file(&live_path);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn budget_trigger_and_target_use_three_quarters_and_five_eighths() {
        let limit = 128 * 1024 * 1024;
        assert_eq!(trigger_bytes(limit), 96 * 1024 * 1024);
        assert_eq!(target_bytes(limit), 80 * 1024 * 1024);
        assert_eq!(
            online_limit_bytes(),
            std::env::var("LILT_ONLINE_COVER_CACHE_LIMIT_MB")
                .ok()
                .and_then(|value| value.trim().parse::<u64>().ok())
                .filter(|mb| *mb > 0)
                .map(|mb| mb * 1024 * 1024)
                .unwrap_or(DEFAULT_ONLINE_LIMIT_MB * 1024 * 1024)
        );
    }

    #[test]
    fn index_save_is_atomic_and_contains_no_stale_evicted_entries_after_reload() {
        let root = temp_root("reload");
        let mut covers = OnlineCovers::new();
        let first = write_online(&root, "online_local_a.jpg", 100);
        let second = write_online(&root, "online_local_b.jpg", 100);
        covers.touch(&root, &first, 10);
        covers.touch(&root, &second, 20);
        covers.save(&root, 30, true);
        let mut leaves: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        leaves.sort();
        assert!(leaves.iter().any(|name| name == INDEX_FILE));
        assert!(!leaves.iter().any(|name| name.contains(".tmp-")));
        // Remove one file behind the index's back; a reload prunes its record.
        fs::remove_file(&first).unwrap();
        let mut reloaded = OnlineCovers::new();
        reloaded.touch(&root, &second, 40);
        assert!(reloaded.entry("online_local_a.jpg").is_none());
        assert!(reloaded.entry("online_local_b.jpg").is_some());
        let _ = Duration::from_secs(0);
        let _ = fs::remove_dir_all(&root);
    }
}
