//! The `host` table exposed to local plugins.
//!
//! Only controlled, local capabilities are installed here. `host.http` is an
//! explicit unavailable stub and there are no socket, websocket, timer,
//! player, filesystem or native-data APIs. No host function prints to stdout
//! or exposes a host filesystem path.

use crate::PluginError;
use crate::budget::Budget;
use crate::crypto;
use crate::http::{self, HttpRequest};
use crate::manifest::Manifest;
use crate::rate_limit;
use crate::value::{DataLimits, json_to_lua, lua_to_json};
use mlua::{Function, Lua, Table, Value};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_LOG_ENTRIES: usize = 256;
const MAX_LOG_MESSAGE_CHARS: usize = 2048;
const STORAGE_LIMIT_BYTES: usize = 1024 * 1024;
const STORAGE_FILE_NAME: &str = "storage.json";

/// One entry captured by `host.log`.
///
/// Logs are kept in a 256-entry ring buffer in memory and are never printed.
/// `take_logs` returns captured entries oldest-first and drains the buffer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    /// Caller-supplied level; `info` when omitted or nil.
    pub level: String,
    /// Message, truncated to 2048 characters.
    pub message: String,
    /// JSON-converted third argument, or null when omitted.
    pub data: Json,
}

struct SharedStorage {
    dir: PathBuf,
    storage: BTreeMap<String, Json>,
}

impl SharedStorage {
    fn load(dir: &Path) -> Result<Self, String> {
        let storage = read_storage_file(dir)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            storage,
        })
    }

    /// Re-read the file while the shared lock is held so writes merge into the
    /// latest on-disk state and reads observe external modifications.
    fn refresh(&mut self) -> Result<(), String> {
        self.storage = read_storage_file(&self.dir)?;
        Ok(())
    }
}

enum StorageHandle {
    /// No `data_dir` (or no declared storage permission): per-runtime memory
    /// only, exactly as before shared storage existed.
    Memory(BTreeMap<String, Json>),
    /// One process-wide cell per normalized plugin data directory. Every
    /// runtime pointed at the same directory shares this state and its lock.
    Shared(Arc<Mutex<SharedStorage>>),
}

static SHARED_STORAGE: OnceLock<Mutex<HashMap<PathBuf, Weak<Mutex<SharedStorage>>>>> =
    OnceLock::new();

fn shared_storage_registry() -> &'static Mutex<HashMap<PathBuf, Weak<Mutex<SharedStorage>>>> {
    SHARED_STORAGE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn read_storage_file(dir: &Path) -> Result<BTreeMap<String, Json>, String> {
    let path = dir.join(STORAGE_FILE_NAME);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("cannot parse persisted storage {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(format!(
            "cannot read persisted storage {}: {error}",
            path.display()
        )),
    }
}

/// Resolve a plugin data directory to one stable registry key per directory.
///
/// The longest existing prefix is canonicalized (removing `.`/`..`, symlinks
/// and Windows verbatim prefixes) and not-yet-created tail components are
/// appended, so creating the second runtime after the first one created the
/// directory still resolves to the same key. Windows comparisons are folded to
/// lowercase because its filesystem is case-insensitive.
fn normalize_storage_dir(dir: &Path) -> PathBuf {
    let absolute = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(dir)
    };
    let mut cleaned = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                cleaned.pop();
            }
            other => cleaned.push(other.as_os_str()),
        }
    }
    let mut existing = cleaned.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|name| name.to_os_string()) else {
            break;
        };
        tail.push(name);
        if !existing.pop() {
            break;
        }
    }
    let mut resolved = fs::canonicalize(&existing).unwrap_or(existing);
    for part in tail.into_iter().rev() {
        resolved.push(part);
    }
    #[cfg(windows)]
    {
        let text = resolved.to_string_lossy();
        if let Some(stripped) = text.strip_prefix(r"\\?\") {
            resolved = PathBuf::from(stripped);
        }
        resolved = PathBuf::from(resolved.to_string_lossy().to_lowercase());
    }
    resolved
}

fn lock_shared_storage(shared: &Arc<Mutex<SharedStorage>>) -> MutexGuard<'_, SharedStorage> {
    shared.lock().unwrap_or_else(|error| error.into_inner())
}

fn open_shared_storage(dir: &Path) -> Result<Arc<Mutex<SharedStorage>>, String> {
    let key = normalize_storage_dir(dir);
    let mut registry = shared_storage_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(existing) = registry.get(&key).and_then(Weak::upgrade) {
        lock_shared_storage(&existing).refresh()?;
        return Ok(existing);
    }
    registry.retain(|_, weak| weak.strong_count() > 0);
    let shared = Arc::new(Mutex::new(SharedStorage::load(&key)?));
    registry.insert(key, Arc::downgrade(&shared));
    Ok(shared)
}

fn prepare_storage_update(
    storage: &BTreeMap<String, Json>,
    key: String,
    value: Option<Json>,
) -> Result<(BTreeMap<String, Json>, Vec<u8>), String> {
    let mut next = storage.clone();
    match value {
        Some(value) => {
            next.insert(key, value);
        }
        None => {
            next.remove(&key);
        }
    }
    let serialized =
        serde_json::to_vec(&next).map_err(|error| format!("cannot serialize storage: {error}"))?;
    if serialized.len() > STORAGE_LIMIT_BYTES {
        return Err("Storage full".into());
    }
    Ok((next, serialized))
}

pub(crate) struct HostState {
    pub(crate) manifest: Manifest,
    pub(crate) logs: VecDeque<LogEntry>,
    storage: StorageHandle,
}

impl HostState {
    pub(crate) fn new(manifest: Manifest, data_dir: Option<PathBuf>) -> Result<Self, PluginError> {
        let storage = if manifest.permissions.storage
            && let Some(dir) = &data_dir
        {
            StorageHandle::Shared(open_shared_storage(dir).map_err(PluginError::Storage)?)
        } else {
            StorageHandle::Memory(BTreeMap::new())
        };
        Ok(Self {
            manifest,
            logs: VecDeque::new(),
            storage,
        })
    }

    fn storage_get(&self, key: &str) -> Result<Option<Json>, String> {
        if !self.manifest.permissions.storage {
            return Ok(None);
        }
        match &self.storage {
            StorageHandle::Memory(storage) => Ok(storage.get(key).cloned()),
            StorageHandle::Shared(shared) => {
                let mut shared = lock_shared_storage(shared);
                shared.refresh()?;
                Ok(shared.storage.get(key).cloned())
            }
        }
    }

    fn storage_keys(&self) -> Result<Vec<String>, String> {
        if !self.manifest.permissions.storage {
            return Ok(Vec::new());
        }
        match &self.storage {
            StorageHandle::Memory(storage) => Ok(storage.keys().cloned().collect()),
            StorageHandle::Shared(shared) => {
                let mut shared = lock_shared_storage(shared);
                shared.refresh()?;
                Ok(shared.storage.keys().cloned().collect())
            }
        }
    }

    /// Transactional storage write: while holding the plugin's in-process
    /// lock, re-read the shared file, merge this one key, enforce the 1 MiB
    /// limit, persist atomically under a unique temporary name, then commit.
    fn update_storage(&mut self, key: String, value: Option<Json>) -> Result<(), String> {
        match &mut self.storage {
            StorageHandle::Memory(storage) => {
                let (next, _bytes) = prepare_storage_update(storage, key, value)?;
                *storage = next;
                Ok(())
            }
            StorageHandle::Shared(shared) => {
                let mut shared = lock_shared_storage(shared);
                shared.refresh()?;
                let (next, bytes) = prepare_storage_update(&shared.storage, key, value)?;
                persist_storage_bytes(&shared.dir, &bytes)?;
                shared.storage = next;
                Ok(())
            }
        }
    }

    fn clear_storage(&mut self) -> Result<(), String> {
        match &mut self.storage {
            StorageHandle::Memory(storage) => {
                storage.clear();
                Ok(())
            }
            StorageHandle::Shared(shared) => {
                let mut shared = lock_shared_storage(shared);
                shared.refresh()?;
                let next = BTreeMap::new();
                let bytes = serde_json::to_vec(&next)
                    .map_err(|error| format!("cannot serialize storage: {error}"))?;
                persist_storage_bytes(&shared.dir, &bytes)?;
                shared.storage = next;
                Ok(())
            }
        }
    }

    fn manifest_info(&self) -> Json {
        let manifest = &self.manifest;
        let mut info = serde_json::to_value(manifest).unwrap_or(Json::Null);
        if let Some(object) = info.as_object_mut() {
            object.insert("runtime".into(), Json::String("native".into()));
            object.insert("plugin".into(), Json::String(manifest.id.clone()));
            object.insert(
                "features".into(),
                Json::Array(
                    features()
                        .into_iter()
                        .map(|feature| Json::String(feature.into()))
                        .collect(),
                ),
            );
            object.insert(
                "normalizedCapabilities".into(),
                Json::Array(
                    manifest
                        .normalized_capabilities()
                        .into_iter()
                        .map(Json::String)
                        .collect(),
                ),
            );
        }
        info
    }
}

static STORAGE_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A per-attempt temporary name so two writers (or a writer and its own retry)
/// never share a temporary file. The pid and atomic counter are unique within
/// the process; random bytes distinguish leftovers from earlier processes.
fn unique_temp_storage_path(dir: &Path) -> PathBuf {
    let counter = STORAGE_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut random = [0u8; 4];
    let suffix = if getrandom::getrandom(&mut random).is_ok() {
        hex::encode(random)
    } else {
        format!(
            "{:x}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos() as u64)
                .unwrap_or(0)
        )
    };
    dir.join(format!(
        "{STORAGE_FILE_NAME}.tmp-{}-{counter}-{suffix}",
        std::process::id()
    ))
}

fn persist_storage_bytes(dir: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    fs::create_dir_all(dir).map_err(|error| format!("cannot create storage directory: {error}"))?;
    let final_path = dir.join(STORAGE_FILE_NAME);
    let temp_path = unique_temp_storage_path(dir);
    let write_result = (|| -> Result<(), String> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|error| format!("cannot write storage temp file: {error}"))?;
        file.write_all(bytes)
            .map_err(|error| format!("cannot write storage temp file: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("cannot sync storage temp file: {error}"))?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temp_path, &final_path) {
        let _ = fs::remove_file(&temp_path);
        // Never delete the existing storage file: a failed replacement must
        // leave the previous copy intact rather than risk losing everything.
        return Err(format!("cannot replace storage: {error}"));
    }
    Ok(())
}

/// Carries a host-side rate-limit rejection out of a Lua callback without
/// losing its meaning. `runtime.rs` unwraps it back into
/// `PluginError::Network("plugin request rate limited: ...")`.
#[derive(Debug)]
pub(crate) struct HostRateLimitError(pub(crate) String);

impl std::fmt::Display for HostRateLimitError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for HostRateLimitError {}

/// Implemented host capabilities. This is a build capability list, not the
/// plugin's granted-permission list: `storage` is implemented even when a
/// particular plugin did not declare `permissions.storage` (its APIs still
/// enforce that declaration at call time).
fn features() -> Vec<&'static str> {
    #[cfg_attr(
        not(any(windows, target_os = "android", target_os = "linux")),
        allow(unused_mut)
    )]
    let mut features = vec![
        "crypto",
        "resources",
        "sleep",
        "json",
        "url",
        "cookie",
        "storage",
    ];
    // Windows uses WinHTTP, Android HttpURLConnection over JNI, Linux rustls.
    #[cfg(any(windows, target_os = "android", target_os = "linux"))]
    features.push("http");
    features
}

fn parse_http_request(spec: &Table) -> mlua::Result<HttpRequest> {
    let url: String = spec
        .get("url")
        .map_err(|error| runtime_error(format!("host.http: invalid `url`: {error}")))?;
    let method: Option<String> = spec
        .get("method")
        .map_err(|error| runtime_error(format!("host.http: invalid `method`: {error}")))?;
    let body = match spec
        .get::<Value>("body")
        .map_err(|error| runtime_error(format!("host.http: invalid `body`: {error}")))?
    {
        Value::Nil => Vec::new(),
        Value::String(text) => text.as_bytes().to_vec(),
        _ => return Err(runtime_error("host.http: `body` must be a string")),
    };
    let mut headers = BTreeMap::new();
    if let Value::Table(table) = spec
        .get::<Value>("headers")
        .map_err(|error| runtime_error(format!("host.http: invalid `headers`: {error}")))?
    {
        for pair in table.pairs::<Value, Value>() {
            let (key, value) =
                pair.map_err(|error| runtime_error(format!("host.http: {error}")))?;
            let Value::String(name) = key else {
                return Err(runtime_error("host.http: header names must be strings"));
            };
            let Value::String(value) = value else {
                return Err(runtime_error("host.http: header values must be strings"));
            };
            let name = name
                .to_str()
                .map_err(|_| runtime_error("host.http: header names must be UTF-8"))?;
            let value = value
                .to_str()
                .map_err(|_| runtime_error("host.http: header values must be UTF-8"))?;
            headers.insert(name.to_string(), value.to_string());
        }
    }
    Ok(HttpRequest {
        url,
        method: method.unwrap_or_else(|| "GET".into()),
        headers,
        body,
    })
}

fn runtime_error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(message.into())
}

fn lock_state<'a>(state: &'a Arc<Mutex<HostState>>) -> mlua::Result<MutexGuard<'a, HostState>> {
    state
        .lock()
        .map_err(|_| runtime_error("host state lock poisoned"))
}

fn percent_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut output = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(byte as char);
        } else {
            output.push('%');
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    output
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err("invalid percent escape: truncated sequence".into());
                }
                let high = hex_value(bytes[index + 1])
                    .ok_or_else(|| "invalid percent escape: non-hex digit".to_string())?;
                let low = hex_value(bytes[index + 2])
                    .ok_or_else(|| "invalid percent escape: non-hex digit".to_string())?;
                output.push((high << 4) | low);
                index += 3;
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    Ok(output)
}

const COOKIE_ATTRIBUTES: &[&str] = &[
    "domain",
    "path",
    "expires",
    "max-age",
    "httponly",
    "secure",
    "samesite",
    "priority",
    "partitioned",
    "version",
    "comment",
];

fn cookie_pairs(text: &str, skip_attributes: bool) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for line in text.split(['\r', '\n']) {
        for segment in line.split(';') {
            let segment = segment.trim();
            if segment.is_empty() {
                continue;
            }
            let Some((name, value)) = segment.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            if skip_attributes
                && COOKIE_ATTRIBUTES
                    .iter()
                    .any(|attribute| attribute.eq_ignore_ascii_case(name))
            {
                continue;
            }
            let name = name.to_owned();
            let value = value.trim().to_owned();
            if let Some(existing) = pairs.iter_mut().find(|(key, _)| *key == name) {
                existing.1 = value;
            } else {
                pairs.push((name, value));
            }
        }
    }
    pairs
}

fn join_cookie_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn cookie_compact(text: &str) -> String {
    join_cookie_pairs(&cookie_pairs(text, true))
}

fn cookie_field(text: &str, name: &str) -> Option<String> {
    cookie_pairs(text, true)
        .into_iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn cookie_merge(previous: &str, updates: &str) -> String {
    let mut pairs = cookie_pairs(previous, false);
    for (name, value) in cookie_pairs(updates, true) {
        if let Some(existing) = pairs.iter_mut().find(|(key, _)| *key == name) {
            existing.1 = value;
        } else {
            pairs.push((name, value));
        }
    }
    join_cookie_pairs(&pairs)
}

fn truncate_chars(text: String, max: usize) -> String {
    if text.chars().count() <= max {
        text
    } else {
        text.chars().take(max).collect()
    }
}

fn manifest_json(lua: &Lua, value: &Json, limits: DataLimits) -> mlua::Result<Value> {
    json_to_lua(lua, value, limits).map_err(runtime_error)
}

/// Install the controlled host table and replace Luau's `require`.
pub(crate) fn install_host(
    lua: &Lua,
    state: &Arc<Mutex<HostState>>,
    resources: Arc<BTreeMap<String, String>>,
    budget: Arc<Budget>,
    limits: DataLimits,
) -> mlua::Result<()> {
    let host = lua.create_table()?;

    {
        host.set(
            "json_encode",
            lua.create_function(move |_lua, value: Value| {
                let json = lua_to_json(value, limits).map_err(runtime_error)?;
                serde_json::to_string(&json).map_err(|error| runtime_error(error.to_string()))
            })?,
        )?;
    }
    {
        host.set(
            "json_decode",
            lua.create_function(move |lua, text: mlua::String| {
                let json: Json = serde_json::from_slice(&text.as_bytes())
                    .map_err(|error| runtime_error(format!("host.json_decode: {error}")))?;
                manifest_json(lua, &json, limits)
            })?,
        )?;
    }
    host.set(
        "url_encode",
        lua.create_function(|_lua, text: mlua::String| Ok(percent_encode(&text.as_bytes())))?,
    )?;
    host.set(
        "url_decode",
        lua.create_function(|lua, text: mlua::String| {
            let decoded = percent_decode(&text.as_bytes()).map_err(runtime_error)?;
            lua.create_string(&decoded)
        })?,
    )?;
    host.set(
        "now",
        lua.create_function(|_lua, ()| {
            Ok(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0))
        })?,
    )?;
    host.set(
        "random_hex",
        lua.create_function(|_lua, count: Option<i64>| {
            let count = count.unwrap_or(16);
            if !(1..=1024).contains(&count) {
                return Err(runtime_error(
                    "host.random_hex: count must be between 1 and 1024",
                ));
            }
            let mut bytes = vec![0u8; count as usize];
            getrandom::getrandom(&mut bytes)
                .map_err(|error| runtime_error(format!("host.random_hex: {error}")))?;
            Ok(hex::encode(bytes))
        })?,
    )?;
    {
        let budget = Arc::clone(&budget);
        host.set(
            "sleep",
            lua.create_function(move |_lua, milliseconds: Option<f64>| {
                let raw = milliseconds.unwrap_or(0.0);
                let millis = if !raw.is_finite() || raw <= 0.0 {
                    0.0
                } else {
                    raw.min(60_000.0)
                };
                let requested = Duration::from_millis(millis as u64);
                if budget.bounded_sleep(requested) {
                    Err(runtime_error(
                        "plugin timed out: exceeded the wall-clock budget",
                    ))
                } else {
                    Ok(())
                }
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        host.set(
            "log",
            lua.create_function(
                move |_lua,
                      (level, message, data): (Option<String>, Option<String>, Option<Value>)| {
                    let level = level.unwrap_or_else(|| "info".to_owned());
                    let message = truncate_chars(message.unwrap_or_default(), MAX_LOG_MESSAGE_CHARS);
                    let data = match data {
                        None | Some(Value::Nil) => Json::Null,
                        Some(value) => lua_to_json(value, limits).map_err(runtime_error)?,
                    };
                    let mut state = lock_state(&state)?;
                    if state.logs.len() >= MAX_LOG_ENTRIES {
                        state.logs.pop_front();
                    }
                    state.logs.push_back(LogEntry {
                        level,
                        message,
                        data,
                    });
                    Ok(())
                },
            )?,
        )?;
    }
    {
        let info_function = lua.create_function({
            let state = Arc::clone(state);
            move |lua, ()| {
                let info = {
                    let state = lock_state(&state)?;
                    state.manifest_info()
                };
                manifest_json(lua, &info, limits)
            }
        })?;
        host.set("info", info_function.clone())?;
        host.set("plugin_info", info_function)?;
    }
    {
        let resource_function = lua.create_function({
            let resources = Arc::clone(&resources);
            move |lua, path: String| match resources.get(&path) {
                Some(text) => Ok(Value::String(lua.create_string(text)?)),
                None => Ok(Value::Nil),
            }
        })?;
        host.set("resource", resource_function.clone())?;
        host.set("read_resource", resource_function)?;
    }
    {
        let resources = Arc::clone(&resources);
        host.set(
            "resource_keys",
            lua.create_function(move |lua, ()| {
                let keys: Vec<String> = resources.keys().cloned().collect();
                lua.create_sequence_from(keys)
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        host.set(
            "storage_get",
            lua.create_function(move |lua, key: String| {
                let value = {
                    let state = lock_state(&state)?;
                    state.storage_get(&key).map_err(runtime_error)?
                };
                match value {
                    Some(value) => manifest_json(lua, &value, limits),
                    None => Ok(Value::Nil),
                }
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        host.set(
            "storage_set",
            lua.create_function(move |_lua, (key, value): (String, Option<Value>)| {
                let mut state = lock_state(&state)?;
                if !state.manifest.permissions.storage {
                    return Err(runtime_error("Storage permission required"));
                }
                let value = match value {
                    None | Some(Value::Nil) => None,
                    Some(value) => Some(lua_to_json(value, limits).map_err(runtime_error)?),
                };
                state.update_storage(key, value).map_err(runtime_error)
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        host.set(
            "storage_keys",
            lua.create_function(move |lua, ()| {
                let keys: Vec<String> = {
                    let state = lock_state(&state)?;
                    state.storage_keys().map_err(runtime_error)?
                };
                lua.create_sequence_from(keys)
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        host.set(
            "storage_clear",
            lua.create_function(move |_lua, ()| {
                let mut state = lock_state(&state)?;
                if !state.manifest.permissions.storage {
                    return Err(runtime_error("Storage permission required"));
                }
                state.clear_storage().map_err(runtime_error)
            })?,
        )?;
    }
    host.set(
        "crypto",
        lua.create_function(|lua, spec: Table| {
            let bytes = crypto::run(&spec)
                .map_err(|error| runtime_error(format!("host.crypto: {error}")))?;
            lua.create_string(&bytes)
        })?,
    )?;
    host.set(
        "cookie_compact",
        lua.create_function(|_lua, text: mlua::String| {
            let bytes = text.as_bytes();
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| runtime_error("host.cookie_compact: text must be UTF-8"))?;
            Ok(cookie_compact(text))
        })?,
    )?;
    host.set(
        "cookie_field",
        lua.create_function(|_lua, (text, name): (mlua::String, String)| {
            let bytes = text.as_bytes();
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| runtime_error("host.cookie_field: text must be UTF-8"))?;
            Ok(cookie_field(text, &name))
        })?,
    )?;
    host.set(
        "cookie_merge",
        lua.create_function(|_lua, (previous, updates): (mlua::String, mlua::String)| {
            let previous_bytes = previous.as_bytes();
            let updates_bytes = updates.as_bytes();
            let previous = std::str::from_utf8(&previous_bytes)
                .map_err(|_| runtime_error("host.cookie_merge: previous must be UTF-8"))?;
            let updates = std::str::from_utf8(&updates_bytes)
                .map_err(|_| runtime_error("host.cookie_merge: updates must be UTF-8"))?;
            Ok(cookie_merge(previous, updates))
        })?,
    )?;
    {
        let state = Arc::clone(state);
        host.set(
            "permissions",
            lua.create_function(move |lua, ()| {
                let declared = {
                    let state = lock_state(&state)?;
                    state.manifest.permissions.data.clone()
                };
                let value = json!({
                    "declared": declared,
                    "granted": Vec::<String>::new(),
                });
                manifest_json(lua, &value, limits)
            })?,
        )?;
    }
    {
        let state = Arc::clone(state);
        let budget = Arc::clone(&budget);
        host.set(
            "http",
            lua.create_function(move |lua, spec: Table| {
                if budget.check_deadline() {
                    return Err(runtime_error(
                        "plugin timed out: exceeded the wall-clock budget",
                    ));
                }
                let request = parse_http_request(&spec)?;
                let (permissions, plugin_id) = {
                    let state = lock_state(&state)?;
                    (
                        state.manifest.permissions.clone(),
                        state.manifest.id.clone(),
                    )
                };
                let limiter = rate_limit::limiter_for(&plugin_id);
                let permit = match limiter.acquire_until(Some(budget.deadline())) {
                    Ok(permit) => permit,
                    Err(error) => {
                        if budget.check_deadline() {
                            return Err(runtime_error(
                                "plugin timed out: exceeded the wall-clock budget",
                            ));
                        }
                        return Err(mlua::Error::external(HostRateLimitError(error)));
                    }
                };
                let response = http::request(&permissions, request).map_err(runtime_error)?;
                rate_limit::record_upstream_status(&plugin_id, response.status);
                drop(permit);
                if budget.check_deadline() {
                    return Err(runtime_error(
                        "plugin timed out: exceeded the wall-clock budget",
                    ));
                }
                let result = lua.create_table()?;
                result.set("status", response.status)?;
                let headers = lua.create_table()?;
                for (name, value) in &response.headers {
                    headers.set(name.as_str(), value.as_str())?;
                }
                result.set("headers", headers)?;
                result.set("body", lua.create_string(&response.body)?)?;
                Ok(result)
            })?,
        )?;
    }

    // `table.freeze` turns the host table into a read-only Luau table, so a
    // plugin cannot replace or remove host functions for itself.
    let table_lib: Table = lua.globals().get("table")?;
    let freeze: Function = table_lib.get("freeze")?;
    freeze.call::<()>(host.clone())?;
    lua.globals().set("host", host)?;
    Ok(())
}
