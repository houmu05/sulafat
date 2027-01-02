//! Stream cache governance for online audio.
//!
//! The network reader still writes a growing file that `lilt-audio` decodes
//! while it downloads. This module owns everything around that file: stable
//! cache identity, sidecar metadata, quota and LRU eviction, active leases,
//! cancellation/commit arbitration, ephemeral playback spools and startup
//! recovery. It never touches the offline download locations or the SAF
//! materialization files under `<data>/streams/saf`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Largest single track admitted to the persistent stream cache; also the
/// per-track cache reservation. Larger streams play through a session spool.
pub(crate) const PERSISTENT_TRACK_MAX_BYTES: u64 = 48 * 1024 * 1024;
const META_VERSION: u32 = 1;
const RESERVE_FLOOR_BYTES: u64 = 128 * 1024 * 1024;
const RESERVE_CEIL_BYTES: u64 = 512 * 1024 * 1024;
const EVICTION_TRIGGER_PERCENT: u64 = 90;
const KEY_HEX_LEN: usize = 32;

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn next_nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let sequence = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{:x}-{}", std::process::id(), nanos, sequence)
}

pub(crate) fn default_limit_bytes() -> u64 {
    if cfg!(target_os = "android") {
        256 * 1024 * 1024
    } else {
        512 * 1024 * 1024
    }
}

pub(crate) fn reserve_bytes(disk_total: u64) -> u64 {
    let two_percent = disk_total / 50;
    two_percent.clamp(RESERVE_FLOOR_BYTES, RESERVE_CEIL_BYTES)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DiskSpace {
    pub(crate) total: u64,
    pub(crate) available: u64,
}

pub(crate) type DiskSpaceProbe = Arc<dyn Fn(&Path) -> Option<DiskSpace> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StreamStoragePolicy {
    PersistentCache,
    SessionSpool,
}

impl StreamStoragePolicy {
    /// Reads an optional plugin stream-result policy. Unknown or missing
    /// values keep the existing persistent-cache behaviour.
    pub(crate) fn from_stream_result(value: &serde_json::Value) -> Self {
        let raw = [
            "cachePolicy",
            "cache_policy",
            "storagePolicy",
            "storage_policy",
        ]
        .iter()
        .find_map(|key| value.get(*key).and_then(serde_json::Value::as_str))
        .unwrap_or("")
        .to_ascii_lowercase();
        if raw.contains("session")
            || raw.contains("spool")
            || raw.contains("no_store")
            || raw.contains("nostore")
            || raw.contains("ephemeral")
        {
            Self::SessionSpool
        } else {
            Self::PersistentCache
        }
    }

    /// Tracks known to exceed the persistent entry cap stream through a
    /// session spool instead of reserving a persistent slot.
    pub(crate) fn admit(self, expected_size: u64) -> Self {
        if self == Self::PersistentCache && expected_size > PERSISTENT_TRACK_MAX_BYTES {
            Self::SessionSpool
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StreamCacheState {
    Writing,
    Complete,
    Invalid,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct StreamCacheMeta {
    pub(crate) version: u32,
    pub(crate) request_key: String,
    pub(crate) variant_key: String,
    pub(crate) provider: String,
    pub(crate) remote_id: String,
    pub(crate) requested_quality: String,
    pub(crate) actual_quality: String,
    pub(crate) suffix: String,
    pub(crate) state: StreamCacheState,
    pub(crate) size: u64,
    pub(crate) created_at: u64,
    pub(crate) last_access: u64,
    #[serde(default)]
    pub(crate) etag: Option<String>,
    #[serde(default)]
    pub(crate) last_modified: Option<String>,
}

/// Shared cancellation flag handed to a play/resolve attempt before the
/// background worker starts. Backend lifecycle changes set it; the download
/// callback polls it and the commit phase arbitrates against it.
#[derive(Clone, Default)]
pub(crate) struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Sleep for `duration` in short slices, waking early when cancelled.
    /// Returns `true` when the wait was interrupted by cancellation.
    pub(crate) fn sleep(&self, duration: Duration) -> bool {
        let deadline = Instant::now() + duration;
        loop {
            if self.is_cancelled() {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            thread::sleep((deadline - now).min(Duration::from_millis(50)));
        }
    }
}

const PHASE_RUNNING: u8 = 0;
const PHASE_COMMITTING: u8 = 1;
const PHASE_CANCELLED: u8 = 2;
const PHASE_FINISHED: u8 = 3;
const PHASE_FAILED: u8 = 4;

#[derive(Clone)]
struct DownloadControl {
    phase: Arc<AtomicU8>,
    token: CancelToken,
}

impl DownloadControl {
    fn new(token: CancelToken) -> Self {
        Self {
            phase: Arc::new(AtomicU8::new(PHASE_RUNNING)),
            token,
        }
    }

    fn try_begin_commit(&self) -> bool {
        if self.token.is_cancelled() {
            let _ = self.phase.compare_exchange(
                PHASE_RUNNING,
                PHASE_CANCELLED,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
            return false;
        }
        self.phase
            .compare_exchange(
                PHASE_RUNNING,
                PHASE_COMMITTING,
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_ok()
    }

    fn finish(&self) {
        self.phase.store(PHASE_FINISHED, Ordering::SeqCst);
    }

    fn fail(&self) {
        loop {
            let current = self.phase.load(Ordering::SeqCst);
            if matches!(current, PHASE_FINISHED | PHASE_CANCELLED | PHASE_FAILED) {
                return;
            }
            if self
                .phase
                .compare_exchange(current, PHASE_FAILED, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                return;
            }
        }
    }
}

/// SHA-256 over length-prefixed fields, truncated to 128 bits of hex for
/// compact, stable filenames.
fn stable_hash(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    let digest = hasher.finalize();
    let mut text = String::with_capacity(KEY_HEX_LEN);
    for byte in &digest[..KEY_HEX_LEN / 2] {
        use std::fmt::Write as _;
        let _ = write!(&mut text, "{byte:02x}");
    }
    text
}

pub(crate) fn normalize_quality(quality: &str) -> String {
    let cleaned: String = quality
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        "exhigh".into()
    } else {
        cleaned
    }
}

pub(crate) fn normalize_suffix(suffix: &str) -> String {
    let cleaned: String = suffix
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        "mp3".into()
    } else {
        cleaned
    }
}

pub(crate) fn request_key(provider: &str, remote_id: &str, requested_quality: &str) -> String {
    let provider = provider.trim().to_ascii_lowercase();
    let requested_quality = normalize_quality(requested_quality);
    stable_hash(&["request", &provider, remote_id, &requested_quality])
}

pub(crate) fn variant_key(actual_quality: &str, suffix: &str) -> String {
    let actual_quality = normalize_quality(actual_quality);
    let suffix = normalize_suffix(suffix);
    stable_hash(&["variant", &actual_quality, &suffix])
}

fn provider_segment(provider: &str) -> String {
    let cleaned: String = provider
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "online".into()
    } else {
        cleaned
    }
}

pub(crate) struct CachedStream {
    pub(crate) path: PathBuf,
    pub(crate) actual_quality: String,
    pub(crate) lease: CacheLease,
}

struct CacheEntry {
    meta: StreamCacheMeta,
    data_path: PathBuf,
    meta_path: PathBuf,
    size: u64,
}

#[derive(Default)]
struct CacheInner {
    recovered: bool,
    used_bytes: u64,
    reserved_bytes: u64,
    entries: HashMap<PathBuf, CacheEntry>,
    in_progress: HashMap<PathBuf, DownloadControl>,
    leases: HashMap<PathBuf, usize>,
    pending_cleanup: HashMap<PathBuf, Option<PathBuf>>,
    spool_paths: HashSet<PathBuf>,
    dirty_access: HashMap<PathBuf, u64>,
}

struct CacheShared {
    inner: Mutex<CacheInner>,
    ready: Condvar,
}

#[derive(Clone)]
pub(crate) struct StreamCache {
    shared: Arc<CacheShared>,
    root: PathBuf,
    spool_root: PathBuf,
    limit_bytes: Arc<AtomicU64>,
    free_space_probe: DiskSpaceProbe,
}

pub(crate) struct PreparedDownload {
    pub(crate) data_path: PathBuf,
    pub(crate) persistent: bool,
    pub(crate) playback_lease: CacheLease,
    pub(crate) writer: CacheWriter,
}

/// RAII lease over one managed cache/spool path. Multiple leases may exist
/// (writer + playback); eviction and cleanup wait until the last one drops.
pub(crate) struct CacheLease {
    cache: StreamCache,
    path: PathBuf,
}

impl CacheLease {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for CacheLease {
    fn drop(&mut self) {
        self.cache.release_lease(&self.path);
    }
}

/// Writer handle for one streaming download. Dropping without a successful
/// `commit` aborts the persistent entry and schedules cleanup after leases are
/// released.
pub(crate) struct CacheWriter {
    cache: StreamCache,
    data_path: PathBuf,
    meta_path: Option<PathBuf>,
    meta: Option<StreamCacheMeta>,
    persistent: bool,
    reservation: u64,
    control: DownloadControl,
    token: CancelToken,
    _lease: Option<CacheLease>,
    file: Option<File>,
    committed: bool,
    no_store: bool,
    etag: Option<String>,
    last_modified: Option<String>,
}

impl CacheWriter {
    pub(crate) fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    pub(crate) fn cancel_token(&self) -> CancelToken {
        self.token.clone()
    }

    pub(crate) fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), String> {
        let Some(file) = self.file.as_mut() else {
            return Err("缓存写入已关闭".into());
        };
        file.write_all(chunk)
            .map_err(|error| format!("写入音频缓存失败：{error}"))
    }

    pub(crate) fn set_validators(&mut self, etag: Option<String>, last_modified: Option<String>) {
        self.etag = etag;
        self.last_modified = last_modified;
    }

    pub(crate) fn mark_no_store(&mut self) {
        self.no_store = true;
    }

    pub(crate) fn is_persistent(&self) -> bool {
        self.persistent
    }

    pub(crate) fn commit(mut self) -> Result<(), String> {
        if let Some(mut file) = self.file.take() {
            file.flush()
                .map_err(|error| format!("刷新音频缓存失败：{error}"))?;
            file.sync_all()
                .map_err(|error| format!("同步音频缓存失败：{error}"))?;
        }
        if !self.persistent {
            self.committed = true;
            return Ok(());
        }
        if self.no_store {
            return Err("音源禁止保留缓存".into());
        }
        if !self.control.try_begin_commit() {
            return Err("cancelled".into());
        }
        let size = fs::metadata(&self.data_path)
            .map(|meta| meta.len())
            .map_err(|error| format!("读取缓存大小失败：{error}"))?;
        let Some(meta_path) = self.meta_path.clone() else {
            return Err("缺少缓存元数据路径".into());
        };
        let Some(meta) = self.meta.as_mut() else {
            return Err("缺少缓存元数据".into());
        };
        meta.state = StreamCacheState::Complete;
        meta.size = size;
        meta.last_access = now_secs();
        meta.etag = self.etag.clone();
        meta.last_modified = self.last_modified.clone();
        let meta_for_disk = meta.clone();
        write_meta_atomic(&meta_path, &meta_for_disk)?;
        {
            let mut inner = self.cache.lock();
            inner.in_progress.remove(&self.data_path);
            if let Some(entry) = inner.entries.get_mut(&self.data_path) {
                entry.meta = meta_for_disk;
                entry.size = size;
            } else {
                inner.entries.insert(
                    self.data_path.clone(),
                    CacheEntry {
                        meta: meta_for_disk,
                        data_path: self.data_path.clone(),
                        meta_path,
                        size,
                    },
                );
            }
            inner.reserved_bytes = inner.reserved_bytes.saturating_sub(self.reservation);
            inner.used_bytes = inner.used_bytes.saturating_add(size);
            inner.dirty_access.remove(&self.data_path);
        }
        self.control.finish();
        self.committed = true;
        Ok(())
    }
}

impl Drop for CacheWriter {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        self.file.take();
        self.control.fail();
        self.cache.abort_download(
            &self.data_path,
            self.meta_path.as_deref(),
            self.persistent,
            self.reservation,
        );
    }
}

impl StreamCache {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self::with_config(
            data_dir.join("streams"),
            data_dir.join("spool"),
            default_limit_bytes(),
            Arc::new(query_disk_space),
        )
    }

    pub(crate) fn with_config(
        root: PathBuf,
        spool_root: PathBuf,
        limit_bytes: u64,
        free_space_probe: DiskSpaceProbe,
    ) -> Self {
        let cache = Self {
            shared: Arc::new(CacheShared {
                inner: Mutex::new(CacheInner::default()),
                ready: Condvar::new(),
            }),
            root,
            spool_root,
            limit_bytes: Arc::new(AtomicU64::new(limit_bytes)),
            free_space_probe,
        };
        #[cfg(test)]
        {
            let temp = std::env::temp_dir();
            let under_temp = cache.root.starts_with(&temp) || cache.spool_root.starts_with(&temp);
            if !under_temp {
                // Unit tests instantiate Backend commands that call
                // ensure_initialized(); never scan or clean the real user
                // data directory from a test binary.
                {
                    let mut inner = cache.lock();
                    inner.recovered = true;
                    cache.shared.ready.notify_all();
                }
                return cache;
            }
        }
        let worker = cache.clone();
        let spawned = thread::Builder::new()
            .name("lilt-cache-recover".into())
            .spawn(move || worker.recover());
        if spawned.is_err() {
            cache.recover();
        }
        cache
    }

    fn lock(&self) -> MutexGuard<'_, CacheInner> {
        self.shared
            .inner
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn wait_recovered(&self) {
        let mut inner = self.lock();
        while !inner.recovered {
            inner = self
                .shared
                .ready
                .wait(inner)
                .unwrap_or_else(|error| error.into_inner());
        }
    }

    /// Change the cache quota at runtime and evict unleased LRU entries down
    /// to the new limit. Returns the remaining used bytes after eviction.
    pub(crate) fn set_limit_bytes(&self, limit_bytes: u64) -> u64 {
        self.limit_bytes.store(limit_bytes, Ordering::Relaxed);
        self.wait_recovered();
        let mut inner = self.lock();
        if inner.used_bytes.saturating_add(inner.reserved_bytes) > limit_bytes {
            self.evict_locked(&mut inner, limit_bytes);
        }
        inner.used_bytes
    }

    pub(crate) fn limit_bytes(&self) -> u64 {
        self.limit_bytes.load(Ordering::Relaxed)
    }

    pub(crate) fn used_bytes(&self) -> u64 {
        self.wait_recovered();
        let inner = self.lock();
        inner.used_bytes
    }

    /// Remove every unleased complete cache entry. Leased (playing) entries
    /// stay until their playback releases them.
    pub(crate) fn clear(&self) -> u64 {
        self.wait_recovered();
        let mut inner = self.lock();
        let mut freed = 0u64;
        let candidates: Vec<(PathBuf, PathBuf)> = inner
            .entries
            .values()
            .filter(|entry| {
                inner.leases.get(&entry.data_path).copied().unwrap_or(0) == 0
                    && !inner.in_progress.contains_key(&entry.data_path)
            })
            .map(|entry| (entry.data_path.clone(), entry.meta_path.clone()))
            .collect();
        for (data_path, meta_path) in candidates {
            let Some(entry) = inner.entries.get(&data_path) else {
                continue;
            };
            let size = entry.size;
            if !remove_cache_file(&data_path) {
                continue;
            }
            let _ = fs::remove_file(&meta_path);
            inner.entries.remove(&data_path);
            inner.dirty_access.remove(&data_path);
            inner.used_bytes = inner.used_bytes.saturating_sub(size);
            freed = freed.saturating_add(size);
        }
        freed
    }

    fn provider_dir(&self, provider: &str) -> PathBuf {
        self.root.join(provider_segment(provider))
    }

    fn data_path_for(
        &self,
        provider: &str,
        request_key: &str,
        variant_key: &str,
        suffix: &str,
    ) -> PathBuf {
        self.provider_dir(provider)
            .join(format!("{request_key}.{variant_key}.{suffix}"))
    }

    fn meta_path_for(&self, provider: &str, request_key: &str, variant_key: &str) -> PathBuf {
        self.provider_dir(provider)
            .join(format!("{request_key}.{variant_key}.meta"))
    }

    /// Fast path before resolving a stream: only an exact requested==actual
    /// complete variant may be reused without contacting the plugin.
    pub(crate) fn lookup_fast(
        &self,
        provider: &str,
        remote_id: &str,
        requested_quality: &str,
    ) -> Option<CachedStream> {
        self.wait_recovered();
        let requested = normalize_quality(requested_quality);
        let req_key = request_key(provider, remote_id, &requested);
        let mut inner = self.lock();
        let mut candidates: Vec<(u64, PathBuf)> = Vec::new();
        let mut stale: Vec<PathBuf> = Vec::new();
        for entry in inner.entries.values() {
            if entry.meta.state != StreamCacheState::Complete {
                continue;
            }
            if !valid_complete_file(entry) {
                stale.push(entry.data_path.clone());
                continue;
            }
            if entry.meta.request_key != req_key {
                continue;
            }
            if normalize_quality(&entry.meta.requested_quality) != requested {
                continue;
            }
            if normalize_quality(&entry.meta.actual_quality) != requested {
                continue;
            }
            if !entry
                .meta
                .provider
                .trim()
                .eq_ignore_ascii_case(provider.trim())
            {
                continue;
            }
            let access = inner
                .dirty_access
                .get(&entry.data_path)
                .copied()
                .unwrap_or(entry.meta.last_access);
            candidates.push((access, entry.data_path.clone()));
        }
        for data_path in stale {
            purge_stale_entry(&mut inner, &data_path);
        }
        let (_, path) = candidates
            .into_iter()
            .max_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)))?;
        let lease = self.acquire_locked(&mut inner, &path, true)?;
        let entry = inner.entries.get(&path)?;
        Some(CachedStream {
            path,
            actual_quality: entry.meta.actual_quality.clone(),
            lease,
        })
    }

    /// Path B: exact variant lookup after the plugin returned the actual
    /// quality and suffix.
    pub(crate) fn lookup_exact(
        &self,
        provider: &str,
        remote_id: &str,
        requested_quality: &str,
        actual_quality: &str,
        suffix: &str,
    ) -> Option<CachedStream> {
        self.wait_recovered();
        let requested = normalize_quality(requested_quality);
        let actual = normalize_quality(actual_quality);
        let suffix = normalize_suffix(suffix);
        let req_key = request_key(provider, remote_id, &requested);
        let var_key = variant_key(&actual, &suffix);
        let data_path = self.data_path_for(provider, &req_key, &var_key, &suffix);
        let mut inner = self.lock();
        let invalid = {
            let entry = inner.entries.get(&data_path)?;
            if entry.meta.state != StreamCacheState::Complete {
                return None;
            }
            if entry.meta.request_key != req_key
                || entry.meta.variant_key != var_key
                || normalize_quality(&entry.meta.requested_quality) != requested
                || normalize_quality(&entry.meta.actual_quality) != actual
                || normalize_suffix(&entry.meta.suffix) != suffix
                || !entry
                    .meta
                    .provider
                    .trim()
                    .eq_ignore_ascii_case(provider.trim())
            {
                return None;
            }
            !valid_complete_file(entry)
        };
        if invalid {
            purge_stale_entry(&mut inner, &data_path);
            return None;
        }
        let entry = inner.entries.get(&data_path)?;
        let actual_quality = entry.meta.actual_quality.clone();
        let lease = self.acquire_locked(&mut inner, &data_path, true)?;
        Some(CachedStream {
            path: data_path,
            actual_quality,
            lease,
        })
    }

    /// Acquire a playback lease for a managed path (complete cache, in-flight
    /// persistent file or spool). Returns `None` for ordinary local files.
    pub(crate) fn acquire_lease_for_path(&self, path: &Path) -> Option<CacheLease> {
        let mut inner = self.lock();
        self.acquire_locked(&mut inner, path, false)
    }

    fn acquire_locked(
        &self,
        inner: &mut CacheInner,
        path: &Path,
        touch: bool,
    ) -> Option<CacheLease> {
        let managed = inner.entries.contains_key(path)
            || inner.in_progress.contains_key(path)
            || inner.spool_paths.contains(path);
        if !managed {
            return None;
        }
        *inner.leases.entry(path.to_path_buf()).or_insert(0) += 1;
        if touch {
            let now = now_secs();
            if let Some(entry) = inner.entries.get_mut(path) {
                entry.meta.last_access = now;
            }
            inner.dirty_access.insert(path.to_path_buf(), now);
        }
        Some(CacheLease {
            cache: self.clone(),
            path: path.to_path_buf(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_download(
        &self,
        provider: &str,
        remote_id: &str,
        requested_quality: &str,
        actual_quality: &str,
        suffix: &str,
        policy: StreamStoragePolicy,
        token: CancelToken,
    ) -> Result<PreparedDownload, String> {
        self.wait_recovered();
        let requested = normalize_quality(requested_quality);
        let actual = normalize_quality(actual_quality);
        let suffix = normalize_suffix(suffix);
        if policy == StreamStoragePolicy::SessionSpool {
            return self.prepare_spool(provider, &suffix, token);
        }
        let req_key = request_key(provider, remote_id, &requested);
        let var_key = variant_key(&actual, &suffix);
        let data_path = self.data_path_for(provider, &req_key, &var_key, &suffix);
        let meta_path = self.meta_path_for(provider, &req_key, &var_key);
        let reservation = PERSISTENT_TRACK_MAX_BYTES;
        let limit = self.limit_bytes.load(Ordering::Relaxed);
        let disk_ok = match (self.free_space_probe)(&self.root) {
            Some(space) => {
                let reserve = reserve_bytes(space.total);
                space.available >= reserve.saturating_add(reservation)
            }
            None => false,
        };
        if !disk_ok || limit < reservation {
            return self.prepare_spool(provider, &suffix, token);
        }
        let mut inner = self.lock();
        if inner.in_progress.contains_key(&data_path) {
            drop(inner);
            return self.prepare_spool(provider, &suffix, token);
        }
        if let Some(existing) = inner.entries.get(&data_path) {
            if valid_complete_file(existing) {
                drop(inner);
                return self.prepare_spool(provider, &suffix, token);
            }
            purge_stale_entry(&mut inner, &data_path);
        }
        let trigger = limit.saturating_mul(EVICTION_TRIGGER_PERCENT) / 100;
        let projected = inner
            .used_bytes
            .saturating_add(inner.reserved_bytes)
            .saturating_add(reservation);
        if projected > trigger {
            self.evict_locked(&mut inner, trigger);
        }
        let projected = inner
            .used_bytes
            .saturating_add(inner.reserved_bytes)
            .saturating_add(reservation);
        if projected > limit {
            drop(inner);
            return self.prepare_spool(provider, &suffix, token);
        }
        let provider_dir = self.provider_dir(provider);
        if fs::create_dir_all(&provider_dir).is_err() {
            drop(inner);
            return self.prepare_spool(provider, &suffix, token);
        }
        if data_path.exists() && fs::remove_file(&data_path).is_err() {
            drop(inner);
            return self.prepare_spool(provider, &suffix, token);
        }
        let file = match OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&data_path)
        {
            Ok(file) => file,
            Err(_) => {
                drop(inner);
                return self.prepare_spool(provider, &suffix, token);
            }
        };
        let now = now_secs();
        let meta = StreamCacheMeta {
            version: META_VERSION,
            request_key: req_key,
            variant_key: var_key,
            provider: provider.to_string(),
            remote_id: remote_id.to_string(),
            requested_quality: requested,
            actual_quality: actual,
            suffix: suffix.clone(),
            state: StreamCacheState::Writing,
            size: 0,
            created_at: now,
            last_access: now,
            etag: None,
            last_modified: None,
        };
        if write_meta_atomic(&meta_path, &meta).is_err() {
            drop(file);
            let _ = fs::remove_file(&data_path);
            drop(inner);
            return self.prepare_spool(provider, &suffix, token);
        }
        let control = DownloadControl::new(token.clone());
        inner.reserved_bytes = inner.reserved_bytes.saturating_add(reservation);
        inner.entries.insert(
            data_path.clone(),
            CacheEntry {
                meta: meta.clone(),
                data_path: data_path.clone(),
                meta_path: meta_path.clone(),
                size: 0,
            },
        );
        inner.in_progress.insert(data_path.clone(), control.clone());
        *inner.leases.entry(data_path.clone()).or_insert(0) += 2;
        drop(inner);
        let playback_lease = CacheLease {
            cache: self.clone(),
            path: data_path.clone(),
        };
        let writer_lease = CacheLease {
            cache: self.clone(),
            path: data_path.clone(),
        };
        let writer = CacheWriter {
            cache: self.clone(),
            data_path: data_path.clone(),
            meta_path: Some(meta_path),
            meta: Some(meta),
            persistent: true,
            reservation,
            control,
            token,
            _lease: Some(writer_lease),
            file: Some(file),
            committed: false,
            no_store: false,
            etag: None,
            last_modified: None,
        };
        Ok(PreparedDownload {
            data_path,
            persistent: true,
            playback_lease,
            writer,
        })
    }

    fn prepare_spool(
        &self,
        provider: &str,
        suffix: &str,
        token: CancelToken,
    ) -> Result<PreparedDownload, String> {
        let dir = self.spool_root.join(provider_segment(provider));
        fs::create_dir_all(&dir).map_err(|error| format!("无法创建播放暂存目录：{error}"))?;
        let path = dir.join(format!("{}.{}", next_nonce(), normalize_suffix(suffix)));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|error| format!("无法创建播放暂存文件：{error}"))?;
        let control = DownloadControl::new(token.clone());
        {
            let mut inner = self.lock();
            inner.spool_paths.insert(path.clone());
            *inner.leases.entry(path.clone()).or_insert(0) += 2;
        }
        let playback_lease = CacheLease {
            cache: self.clone(),
            path: path.clone(),
        };
        let writer_lease = CacheLease {
            cache: self.clone(),
            path: path.clone(),
        };
        let writer = CacheWriter {
            cache: self.clone(),
            data_path: path.clone(),
            meta_path: None,
            meta: None,
            persistent: false,
            reservation: 0,
            control,
            token,
            _lease: Some(writer_lease),
            file: Some(file),
            committed: false,
            no_store: false,
            etag: None,
            last_modified: None,
        };
        Ok(PreparedDownload {
            data_path: path,
            persistent: false,
            playback_lease,
            writer,
        })
    }

    fn evict_locked(&self, inner: &mut CacheInner, target: u64) {
        let mut candidates: Vec<(u64, PathBuf)> = inner
            .entries
            .values()
            .filter(|entry| {
                entry.meta.state == StreamCacheState::Complete
                    && inner.leases.get(&entry.data_path).copied().unwrap_or(0) == 0
                    && !inner.in_progress.contains_key(&entry.data_path)
            })
            .map(|entry| {
                let access = inner
                    .dirty_access
                    .get(&entry.data_path)
                    .copied()
                    .unwrap_or(entry.meta.last_access);
                (access, entry.data_path.clone())
            })
            .collect();
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, path) in candidates {
            let projected = inner
                .used_bytes
                .saturating_add(inner.reserved_bytes)
                .saturating_add(PERSISTENT_TRACK_MAX_BYTES);
            if projected <= target {
                break;
            }
            let Some(entry) = inner.entries.get(&path) else {
                continue;
            };
            let meta_path = entry.meta_path.clone();
            let size = entry.size;
            if !remove_cache_file(&path) {
                continue;
            }
            let _ = fs::remove_file(&meta_path);
            inner.entries.remove(&path);
            inner.dirty_access.remove(&path);
            inner.used_bytes = inner.used_bytes.saturating_sub(size);
        }
    }

    fn abort_download(
        &self,
        data_path: &Path,
        meta_path: Option<&Path>,
        persistent: bool,
        reservation: u64,
    ) {
        if !persistent {
            return;
        }
        let mut inner = self.lock();
        inner.in_progress.remove(data_path);
        if let Some(entry) = inner.entries.remove(data_path) {
            inner.used_bytes = inner.used_bytes.saturating_sub(entry.size);
        }
        inner.reserved_bytes = inner.reserved_bytes.saturating_sub(reservation);
        inner.dirty_access.remove(data_path);
        inner
            .pending_cleanup
            .insert(data_path.to_path_buf(), meta_path.map(Path::to_path_buf));
    }

    fn release_lease(&self, path: &Path) {
        let mut flush: Option<(PathBuf, StreamCacheMeta)> = None;
        let mut remove_targets: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
        {
            let mut inner = self.lock();
            if let Some(count) = inner.leases.get_mut(path) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    inner.leases.remove(path);
                    if let Some(meta_path) = inner.pending_cleanup.remove(path) {
                        remove_targets.push((path.to_path_buf(), meta_path));
                    } else if inner.spool_paths.remove(path) {
                        remove_targets.push((path.to_path_buf(), None));
                    } else if inner.dirty_access.remove(path).is_some()
                        && let Some(entry) = inner.entries.get(path)
                        && entry.meta.state == StreamCacheState::Complete
                    {
                        flush = Some((entry.meta_path.clone(), entry.meta.clone()));
                    }
                }
            }
        }
        for (data_path, meta_path) in remove_targets {
            if let Some(meta_path) = meta_path {
                let _ = fs::remove_file(meta_path);
            }
            let _ = fs::remove_file(data_path);
        }
        if let Some((meta_path, meta)) = flush {
            let _ = write_meta_atomic(&meta_path, &meta);
        }
    }

    fn recover(&self) {
        {
            let inner = self.lock();
            if inner.recovered {
                return;
            }
        }
        let mut entries: HashMap<PathBuf, CacheEntry> = HashMap::new();
        let mut used_bytes = 0u64;
        if let Ok(providers) = fs::read_dir(&self.root) {
            for provider in providers.flatten() {
                let provider_path = provider.path();
                let provider_name = provider.file_name();
                let Some(dir_name) = provider_name.to_str().map(str::to_string) else {
                    continue;
                };
                if dir_name == "saf" || !provider_path.is_dir() {
                    continue;
                }
                let files: Vec<(String, PathBuf)> = fs::read_dir(&provider_path)
                    .map(|entries| {
                        entries
                            .flatten()
                            .filter(|entry| entry.path().is_file())
                            .filter_map(|entry| {
                                entry
                                    .file_name()
                                    .to_str()
                                    .map(|name| (name.to_string(), entry.path()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut expected: HashSet<String> = HashSet::new();
                let mut entries_from_meta: Vec<(PathBuf, CacheEntry)> = Vec::new();
                for (name, path) in &files {
                    if !name.ends_with(".meta") {
                        continue;
                    }
                    let stem = name.trim_end_matches(".meta");
                    match parse_meta_file(path) {
                        Some(meta)
                            if format!("{}.{}", meta.request_key, meta.variant_key) == stem
                                && provider_segment(&meta.provider) == dir_name =>
                        {
                            let data_path = provider_path.join(format!(
                                "{}.{}.{}",
                                meta.request_key, meta.variant_key, meta.suffix
                            ));
                            let data_name = data_path
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default()
                                .to_string();
                            let valid_size = fs::metadata(&data_path)
                                .ok()
                                .filter(|stat| stat.is_file())
                                .map(|stat| stat.len());
                            if meta.state == StreamCacheState::Complete
                                && valid_size == Some(meta.size)
                            {
                                expected.insert(name.clone());
                                expected.insert(data_name);
                                entries_from_meta.push((
                                    data_path.clone(),
                                    CacheEntry {
                                        meta,
                                        data_path: data_path.clone(),
                                        meta_path: path.clone(),
                                        size: valid_size.unwrap_or(0),
                                    },
                                ));
                            } else {
                                let _ = fs::remove_file(&data_path);
                                let _ = fs::remove_file(path);
                            }
                        }
                        _ => {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
                for (name, path) in &files {
                    if expected.contains(name) || name.ends_with(".meta") {
                        continue;
                    }
                    let _ = fs::remove_file(path);
                }
                for (data_path, entry) in entries_from_meta {
                    used_bytes = used_bytes.saturating_add(entry.size);
                    entries.insert(data_path, entry);
                }
            }
        }
        let _ = fs::remove_dir_all(&self.spool_root);
        let mut inner = self.lock();
        if inner.recovered {
            return;
        }
        inner.entries = entries;
        inner.used_bytes = used_bytes;
        inner.reserved_bytes = 0;
        inner.in_progress.clear();
        inner.leases.clear();
        inner.pending_cleanup.clear();
        inner.spool_paths.clear();
        inner.dirty_access.clear();
        inner.recovered = true;
        self.shared.ready.notify_all();
    }
}

fn remove_cache_file(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

fn purge_stale_entry(inner: &mut CacheInner, data_path: &Path) {
    if let Some(entry) = inner.entries.remove(data_path) {
        inner.dirty_access.remove(data_path);
        inner.used_bytes = inner.used_bytes.saturating_sub(entry.size);
        let _ = fs::remove_file(&entry.data_path);
        let _ = fs::remove_file(&entry.meta_path);
    }
}

fn valid_complete_file(entry: &CacheEntry) -> bool {
    if entry.meta.state != StreamCacheState::Complete {
        return false;
    }
    match fs::metadata(&entry.data_path) {
        Ok(stat) => stat.is_file() && stat.len() == entry.meta.size && stat.len() == entry.size,
        Err(_) => false,
    }
}

fn parse_meta_file(path: &Path) -> Option<StreamCacheMeta> {
    let text = fs::read_to_string(path).ok()?;
    let meta: StreamCacheMeta = serde_json::from_str(&text).ok()?;
    if meta.version != META_VERSION {
        return None;
    }
    if meta.provider.trim().is_empty() || meta.remote_id.is_empty() {
        return None;
    }
    if meta.suffix.is_empty() || meta.suffix.chars().any(|ch| !ch.is_ascii_alphanumeric()) {
        return None;
    }
    if meta.request_key != request_key(&meta.provider, &meta.remote_id, &meta.requested_quality) {
        return None;
    }
    if meta.variant_key != variant_key(&meta.actual_quality, &meta.suffix) {
        return None;
    }
    Some(meta)
}

fn write_meta_atomic(meta_path: &Path, meta: &StreamCacheMeta) -> Result<(), String> {
    let Some(parent) = meta_path.parent() else {
        return Err("缓存元数据路径无效".into());
    };
    fs::create_dir_all(parent).map_err(|error| format!("无法创建缓存目录：{error}"))?;
    let text =
        serde_json::to_string(meta).map_err(|error| format!("序列化缓存元数据失败：{error}"))?;
    let Some(file_name) = meta_path.file_name().and_then(|name| name.to_str()) else {
        return Err("缓存元数据文件名无效".into());
    };
    let temp = parent.join(format!("{file_name}.tmp.{}", next_nonce()));
    {
        let mut file =
            File::create(&temp).map_err(|error| format!("无法创建缓存元数据临时文件：{error}"))?;
        file.write_all(text.as_bytes())
            .map_err(|error| format!("写入缓存元数据失败：{error}"))?;
        file.sync_all()
            .map_err(|error| format!("同步缓存元数据失败：{error}"))?;
    }
    if let Err(error) = atomic_replace(&temp, meta_path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("替换缓存元数据失败：{error}"));
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn atomic_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            flags: u32,
        ) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let source_wide: Vec<u16> = source
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dest_wide: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let ok = unsafe {
        MoveFileExW(
            source_wide.as_ptr(),
            dest_wide.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok != 0 {
        return Ok(());
    }
    Err(io::Error::last_os_error())
}

#[cfg(not(windows))]
pub(crate) fn atomic_replace(source: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(source, destination)
}

#[cfg(windows)]
pub(crate) fn query_disk_space(path: &Path) -> Option<DiskSpace> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            directory_name: *const u16,
            free_bytes_available: *mut u64,
            total_number_of_bytes: *mut u64,
            total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }
    let mut target = path.to_path_buf();
    while !target.exists() {
        if !target.pop() {
            return None;
        }
    }
    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let ok =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut total_free) };
    if ok == 0 {
        return None;
    }
    Some(DiskSpace { total, available })
}

#[cfg(unix)]
pub(crate) fn query_disk_space(path: &Path) -> Option<DiskSpace> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let mut target = path.to_path_buf();
    while !target.exists() {
        if !target.pop() {
            return None;
        }
    }
    let c_path = CString::new(target.as_os_str().as_bytes()).ok()?;
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stats) } != 0 {
        return None;
    }
    let unit = stats.f_frsize as u64;
    let total = (stats.f_blocks as u64).saturating_mul(unit);
    let available = (stats.f_bavail as u64).saturating_mul(unit);
    Some(DiskSpace { total, available })
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn query_disk_space(_path: &Path) -> Option<DiskSpace> {
    None
}

/// Wait for the initial buffer without spinning forever after cancellation.
pub(crate) fn wait_for_buffer(
    gate: &lilt_audio::StreamGate,
    target_bytes: u64,
    cancel: &CancelToken,
) -> Result<(), String> {
    loop {
        if cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let status = gate.wait_update(Duration::from_millis(100));
        if status.cancelled {
            return Err("cancelled".into());
        }
        if let Some(message) = status.failed {
            return Err(message);
        }
        if status.complete || status.downloaded >= target_bytes {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "lilt-stream-cache-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_cache(root: &Path, limit: u64, available: Option<u64>) -> StreamCache {
        let total = 10 * 1024 * 1024 * 1024u64;
        let probe: DiskSpaceProbe =
            Arc::new(move |_path| available.map(|available| DiskSpace { total, available }));
        let cache =
            StreamCache::with_config(root.join("streams"), root.join("spool"), limit, probe);
        cache.wait_recovered();
        cache
    }

    fn meta_for(
        provider: &str,
        remote_id: &str,
        requested: &str,
        actual: &str,
        suffix: &str,
    ) -> StreamCacheMeta {
        StreamCacheMeta {
            version: META_VERSION,
            request_key: request_key(provider, remote_id, requested),
            variant_key: variant_key(actual, suffix),
            provider: provider.into(),
            remote_id: remote_id.into(),
            requested_quality: requested.into(),
            actual_quality: actual.into(),
            suffix: suffix.into(),
            state: StreamCacheState::Complete,
            size: 0,
            created_at: 1,
            last_access: 1,
            etag: None,
            last_modified: None,
        }
    }

    fn write_complete(
        root: &Path,
        provider: &str,
        remote_id: &str,
        requested: &str,
        actual: &str,
        suffix: &str,
        bytes: &[u8],
        access: u64,
    ) -> (PathBuf, PathBuf) {
        let dir = root.join("streams").join(provider_segment(provider));
        fs::create_dir_all(&dir).unwrap();
        let req = request_key(provider, remote_id, requested);
        let var = variant_key(actual, suffix);
        let data = dir.join(format!("{req}.{var}.{suffix}"));
        let meta_path = dir.join(format!("{req}.{var}.meta"));
        fs::write(&data, bytes).unwrap();
        let mut meta = meta_for(provider, remote_id, requested, actual, suffix);
        meta.size = bytes.len() as u64;
        meta.last_access = access;
        write_meta_atomic(&meta_path, &meta).unwrap();
        (data, meta_path)
    }

    #[test]
    fn keys_are_stable_and_normalized() {
        let a = request_key("Netease", "123", " EXHIGH ");
        let b = request_key("netease", "123", "exhigh");
        assert_eq!(a, b);
        assert_eq!(a.len(), KEY_HEX_LEN);
        assert_eq!(variant_key("EXHIGH", ".MP3"), variant_key("exhigh", "mp3"));
        assert_ne!(
            request_key("netease", "1", "lossless"),
            request_key("netease", "1", "exhigh")
        );
    }

    #[test]
    fn atomic_replace_overwrites_existing_metadata_file() {
        let dir = temp_root("atomic");
        let source = dir.join("source.tmp");
        let destination = dir.join("destination.meta");
        fs::write(&source, b"new").unwrap();
        fs::write(&destination, b"old").unwrap();
        atomic_replace(&source, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"new");
        assert!(!source.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lookup_fast_only_accepts_exact_requested_quality() {
        let dir = temp_root("lookup");
        let root = dir.join("streams").join("netease");
        fs::create_dir_all(&root).unwrap();
        write_complete(
            &dir,
            "netease",
            "1",
            "lossless",
            "exhigh",
            "mp3",
            b"downgraded",
            5,
        );
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        assert!(cache.lookup_fast("netease", "1", "lossless").is_none());
        assert!(
            cache
                .lookup_exact("netease", "1", "lossless", "exhigh", "mp3")
                .is_some()
        );
        let (_, _) = write_complete(&dir, "netease", "1", "exhigh", "exhigh", "mp3", b"exact", 7);
        let cache2 = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let hit = cache2.lookup_fast("netease", "1", "exhigh").unwrap();
        assert_eq!(hit.actual_quality, "exhigh");
        assert_eq!(fs::read(&hit.path).unwrap(), b"exact");
        assert!(cache2.lookup_fast("netease", "1", "lossless").is_none());
        drop(hit);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovery_validates_size_cleans_orphans_and_keeps_saf() {
        let dir = temp_root("recover");
        let providers = dir.join("streams").join("netease");
        fs::create_dir_all(&providers).unwrap();
        write_complete(&dir, "netease", "1", "exhigh", "exhigh", "mp3", b"good", 10);
        let (bad_data, bad_meta) =
            write_complete(&dir, "netease", "2", "exhigh", "exhigh", "mp3", b"bad!", 11);
        fs::write(&bad_meta, b"{not-json").unwrap();
        let legacy = providers.join("123.exhigh.exhigh.abc-1.mp3");
        fs::write(&legacy, b"legacy-data").unwrap();
        fs::write(providers.join("123.exhigh.exhigh.abc-1.mp3.done"), b"1").unwrap();
        fs::write(providers.join("123.exhigh.exhigh.abc-2.mp3"), b"partial").unwrap();
        let tmp_meta = providers.join("aa.bb.meta.tmp.9");
        fs::write(&tmp_meta, b"{}").unwrap();
        let saf = dir.join("streams").join("saf");
        fs::create_dir_all(&saf).unwrap();
        fs::write(saf.join("keep.flac"), b"saf").unwrap();
        let spool = dir.join("spool").join("netease");
        fs::create_dir_all(&spool).unwrap();
        fs::write(spool.join("old.mp3"), b"spool").unwrap();
        // Make the second valid meta have a wrong size first.
        let (size_data, size_meta) =
            write_complete(&dir, "netease", "3", "exhigh", "exhigh", "mp3", b"good", 12);
        let mut meta = parse_meta_file(&size_meta).unwrap();
        meta.size = 999;
        write_meta_atomic(&size_meta, &meta).unwrap();
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let hit = cache.lookup_fast("netease", "1", "exhigh").unwrap();
        assert_eq!(fs::read(&hit.path).unwrap(), b"good");
        drop(hit);
        assert!(cache.lookup_fast("netease", "2", "exhigh").is_none());
        assert!(cache.lookup_fast("netease", "3", "exhigh").is_none());
        assert!(!legacy.exists());
        assert!(!providers.join("123.exhigh.exhigh.abc-1.mp3.done").exists());
        assert!(!providers.join("123.exhigh.exhigh.abc-2.mp3").exists());
        assert!(!tmp_meta.exists());
        assert!(!bad_data.exists());
        assert!(!size_data.exists());
        assert!(saf.join("keep.flac").is_file());
        assert!(!spool.join("old.mp3").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quota_reservation_evicts_lru_but_respects_lease() {
        let dir = temp_root("quota");
        // A single 48 MiB reservation already crosses the 90% trigger under
        // a 50 MiB quota, so each new task attempts eviction while the leased
        // older entry is protected.
        let limit = 50 * 1024 * 1024;
        let cache = test_cache(&dir, limit, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let first = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        assert!(first.persistent);
        let PreparedDownload {
            writer,
            playback_lease,
            ..
        } = first;
        let mut writer = writer;
        writer.write_chunk(&vec![1u8; 64]).unwrap();
        writer.commit().unwrap();
        drop(playback_lease);
        let hit = cache.lookup_fast("netease", "1", "exhigh").unwrap();
        let second = cache
            .prepare_download(
                "netease",
                "2",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        assert!(second.persistent);
        let PreparedDownload {
            writer,
            playback_lease,
            ..
        } = second;
        let mut writer = writer;
        writer.write_chunk(&vec![2u8; 64]).unwrap();
        writer.commit().unwrap();
        drop(playback_lease);
        let third = cache
            .prepare_download(
                "netease",
                "3",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        assert!(third.persistent);
        // The leased older entry survives; the unleased newer one is evicted.
        assert!(
            cache
                .lookup_exact("netease", "2", "exhigh", "exhigh", "mp3")
                .is_none()
        );
        assert!(
            cache
                .lookup_exact("netease", "1", "exhigh", "exhigh", "mp3")
                .is_some()
        );
        drop(third);
        drop(hit);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn low_disk_space_or_probe_failure_uses_session_spool() {
        let dir = temp_root("space");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(1024));
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                CancelToken::new(),
            )
            .unwrap();
        assert!(!prepared.persistent);
        let PreparedDownload {
            data_path: path,
            playback_lease,
            writer,
            ..
        } = prepared;
        assert!(path.starts_with(dir.join("spool")));
        drop(writer);
        assert!(path.is_file());
        drop(playback_lease);
        assert!(!path.exists());

        let unknown = test_cache(&dir, 512 * 1024 * 1024, None);
        let prepared = unknown
            .prepare_download(
                "netease",
                "2",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                CancelToken::new(),
            )
            .unwrap();
        assert!(!prepared.persistent);
        let PreparedDownload {
            data_path: path,
            playback_lease,
            writer,
            ..
        } = prepared;
        drop(writer);
        drop(playback_lease);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancellation_aborts_before_commit_but_commit_wins_after_running() {
        let token = CancelToken::new();
        let control = DownloadControl::new(token.clone());
        assert!(control.try_begin_commit());
        token.cancel();
        control.finish();
        let token = CancelToken::new();
        let control = DownloadControl::new(token.clone());
        token.cancel();
        assert!(!control.try_begin_commit());
    }

    #[test]
    fn cancelled_download_cleans_file_after_last_lease_release() {
        let dir = temp_root("cancel");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        assert!(prepared.persistent);
        let PreparedDownload {
            data_path,
            persistent,
            playback_lease,
            writer,
        } = prepared;
        assert!(persistent);
        let meta_path = cache.meta_path_for(
            "netease",
            &request_key("netease", "1", "exhigh"),
            &variant_key("exhigh", "mp3"),
        );
        assert!(data_path.is_file());
        assert!(meta_path.is_file());
        token.cancel();
        drop(writer);
        // Playback lease is still held; file remains until release.
        assert!(data_path.is_file());
        drop(playback_lease);
        assert!(!data_path.exists());
        assert!(!meta_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn spool_is_deleted_after_writer_and_playback_leases_release() {
        let dir = temp_root("spool");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::SessionSpool,
                CancelToken::new(),
            )
            .unwrap();
        assert!(!prepared.persistent);
        let PreparedDownload {
            data_path: path,
            writer,
            playback_lease: lease,
            ..
        } = prepared;
        assert!(path.is_file());
        writer.commit().unwrap();
        assert!(path.is_file());
        drop(lease);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_progress_variant_gets_spool_instead_of_second_writer() {
        let dir = temp_root("inprogress");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let first = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        assert!(first.persistent);
        let second = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token,
            )
            .unwrap();
        assert!(!second.persistent);
        drop(second);
        drop(first);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_store_metadata_prevents_complete_commit() {
        let dir = temp_root("nostore");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                CancelToken::new(),
            )
            .unwrap();
        let PreparedDownload {
            data_path,
            persistent,
            playback_lease,
            mut writer,
        } = prepared;
        assert!(persistent);
        writer.write_chunk(b"bytes").unwrap();
        writer.mark_no_store();
        assert!(writer.commit().is_err());
        assert!(data_path.is_file());
        drop(playback_lease);
        assert!(!data_path.exists());
        assert!(cache.lookup_fast("netease", "1", "exhigh").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_before_commit_fails_and_cleans_up() {
        let dir = temp_root("cancel-commit");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token.clone(),
            )
            .unwrap();
        let PreparedDownload {
            data_path,
            playback_lease,
            mut writer,
            ..
        } = prepared;
        writer.write_chunk(b"bytes").unwrap();
        token.cancel();
        assert!(writer.commit().is_err());
        drop(playback_lease);
        assert!(!data_path.exists());
        assert!(cache.lookup_fast("netease", "1", "exhigh").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn eviction_prefers_least_recently_accessed_entry() {
        let dir = temp_root("lru");
        let cache = test_cache(&dir, 54 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let payload = vec![7u8; 600 * 1024];
        for id in ["1", "2"] {
            let prepared = cache
                .prepare_download(
                    "netease",
                    id,
                    "exhigh",
                    "exhigh",
                    "mp3",
                    StreamStoragePolicy::PersistentCache,
                    token.clone(),
                )
                .unwrap();
            let PreparedDownload {
                writer,
                playback_lease,
                ..
            } = prepared;
            let mut writer = writer;
            writer.write_chunk(&payload).unwrap();
            writer.commit().unwrap();
            drop(playback_lease);
        }
        {
            let mut inner = cache.lock();
            for entry in inner.entries.values_mut() {
                entry.meta.last_access = match entry.meta.remote_id.as_str() {
                    "1" => 100,
                    _ => 200,
                };
            }
        }
        let third = cache
            .prepare_download(
                "netease",
                "3",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token,
            )
            .unwrap();
        assert!(third.persistent);
        assert!(
            cache
                .lookup_exact("netease", "1", "exhigh", "exhigh", "mp3")
                .is_none()
        );
        assert!(
            cache
                .lookup_exact("netease", "2", "exhigh", "exhigh", "mp3")
                .is_some()
        );
        drop(third);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn touch_flushes_last_access_after_last_lease_release() {
        let dir = temp_root("touch");
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let token = CancelToken::new();
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                token,
            )
            .unwrap();
        let PreparedDownload {
            writer,
            playback_lease,
            ..
        } = prepared;
        let mut writer = writer;
        writer.write_chunk(b"bytes").unwrap();
        writer.commit().unwrap();
        drop(playback_lease);
        let meta_path = cache.meta_path_for(
            "netease",
            &request_key("netease", "1", "exhigh"),
            &variant_key("exhigh", "mp3"),
        );
        let mut meta = parse_meta_file(&meta_path).unwrap();
        meta.last_access = 1;
        write_meta_atomic(&meta_path, &meta).unwrap();
        let hit = cache.lookup_fast("netease", "1", "exhigh").unwrap();
        drop(hit);
        let after = parse_meta_file(&meta_path).unwrap().last_access;
        assert!(after > 1, "last_access should be flushed (got {after})");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_disk_space_reads_volume_metrics() {
        let dir = temp_root("disk");
        let space = query_disk_space(&dir).expect("disk space query");
        assert!(space.total > 0);
        assert!(space.available <= space.total);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reserve_formula_clamps_thresholds() {
        assert_eq!(reserve_bytes(1024 * 1024 * 1024), RESERVE_FLOOR_BYTES);
        assert_eq!(reserve_bytes(100 * 1024 * 1024 * 1024), RESERVE_CEIL_BYTES);
    }

    #[test]
    fn runtime_limit_shrink_and_clear_respect_leases() {
        let dir = temp_root("limit");
        write_complete(
            &dir, "netease", "1", "exhigh", "exhigh", "mp3", b"first", 10,
        );
        write_complete(
            &dir, "netease", "2", "exhigh", "exhigh", "mp3", b"second", 11,
        );
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        assert_eq!(cache.limit_bytes(), 512 * 1024 * 1024);
        assert!(cache.used_bytes() > 0);
        let leased = cache.lookup_fast("netease", "1", "exhigh").unwrap();
        let freed = cache.clear();
        assert!(freed > 0);
        // Leased entry survives; the other entry is removed.
        assert!(cache.lookup_fast("netease", "1", "exhigh").is_some());
        assert!(
            cache
                .lookup_exact("netease", "2", "exhigh", "exhigh", "mp3")
                .is_none()
        );
        drop(leased);
        let freed_rest = cache.clear();
        assert!(freed_rest > 0);
        assert_eq!(cache.used_bytes(), 0);
        cache.set_limit_bytes(256 * 1024 * 1024);
        assert_eq!(cache.limit_bytes(), 256 * 1024 * 1024);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn externally_removed_cache_files_are_reaped_and_reused() {
        let dir = temp_root("reaped");
        let (data, meta) = write_complete(
            &dir, "netease", "1", "exhigh", "exhigh", "mp3", b"cached", 10,
        );
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        let hit = cache.lookup_fast("netease", "1", "exhigh").unwrap();
        assert_eq!(fs::read(&hit.path).unwrap(), b"cached");
        drop(hit);
        // The OS may clear the app cache while the process is running.
        fs::remove_file(&data).unwrap();
        assert!(cache.lookup_fast("netease", "1", "exhigh").is_none());
        assert!(!meta.exists());
        assert_eq!(cache.used_bytes(), 0);
        let prepared = cache
            .prepare_download(
                "netease",
                "1",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                CancelToken::new(),
            )
            .unwrap();
        assert!(prepared.persistent);
        drop(prepared);

        let (data2, _) =
            write_complete(&dir, "netease", "2", "exhigh", "exhigh", "mp3", b"gone", 11);
        let cache2 = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        fs::remove_file(&data2).unwrap();
        let prepared = cache2
            .prepare_download(
                "netease",
                "2",
                "exhigh",
                "exhigh",
                "mp3",
                StreamStoragePolicy::PersistentCache,
                CancelToken::new(),
            )
            .unwrap();
        assert!(prepared.persistent);
        assert_eq!(cache2.used_bytes(), 0);
        drop(prepared);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_releases_accounting_for_files_missing_on_disk() {
        let dir = temp_root("clear-missing");
        let (data, meta) = write_complete(
            &dir, "netease", "1", "exhigh", "exhigh", "mp3", b"cached", 10,
        );
        let cache = test_cache(&dir, 512 * 1024 * 1024, Some(8 * 1024 * 1024 * 1024));
        assert!(cache.used_bytes() > 0);
        fs::remove_file(&data).unwrap();
        let freed = cache.clear();
        assert!(freed > 0);
        assert_eq!(cache.used_bytes(), 0);
        assert!(!meta.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_policy_parses_plugin_result() {
        let session = serde_json::json!({"cachePolicy": "session_spool"});
        assert_eq!(
            StreamStoragePolicy::from_stream_result(&session),
            StreamStoragePolicy::SessionSpool
        );
        let no_store = serde_json::json!({"cache_policy": "no_store"});
        assert_eq!(
            StreamStoragePolicy::from_stream_result(&no_store),
            StreamStoragePolicy::SessionSpool
        );
        let default = serde_json::json!({});
        assert_eq!(
            StreamStoragePolicy::from_stream_result(&default),
            StreamStoragePolicy::PersistentCache
        );
    }

    #[test]
    fn oversized_expected_tracks_use_session_spool() {
        assert_eq!(
            StreamStoragePolicy::PersistentCache.admit(PERSISTENT_TRACK_MAX_BYTES),
            StreamStoragePolicy::PersistentCache
        );
        assert_eq!(
            StreamStoragePolicy::PersistentCache.admit(PERSISTENT_TRACK_MAX_BYTES + 1),
            StreamStoragePolicy::SessionSpool
        );
        assert_eq!(
            StreamStoragePolicy::SessionSpool.admit(0),
            StreamStoragePolicy::SessionSpool
        );
    }
}
