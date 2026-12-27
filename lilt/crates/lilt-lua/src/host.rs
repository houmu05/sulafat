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
use crate::value::{DataLimits, json_to_lua, lua_to_json};
use mlua::{Function, Lua, Table, Value};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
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

pub(crate) struct HostState {
    pub(crate) manifest: Manifest,
    pub(crate) logs: VecDeque<LogEntry>,
    pub(crate) storage: BTreeMap<String, Json>,
    pub(crate) data_dir: Option<PathBuf>,
}

impl HostState {
    pub(crate) fn new(manifest: Manifest, data_dir: Option<PathBuf>) -> Result<Self, PluginError> {
        let mut storage = BTreeMap::new();
        if manifest.permissions.storage
            && let Some(dir) = &data_dir
        {
            let path = dir.join(STORAGE_FILE_NAME);
            match fs::read(&path) {
                Ok(bytes) => {
                    storage = serde_json::from_slice(&bytes).map_err(|error| {
                        PluginError::Storage(format!(
                            "cannot parse persisted storage {}: {error}",
                            path.display()
                        ))
                    })?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(PluginError::Storage(format!(
                        "cannot read persisted storage {}: {error}",
                        path.display()
                    )));
                }
            }
        }
        Ok(Self {
            manifest,
            logs: VecDeque::new(),
            storage,
            data_dir,
        })
    }

    /// Transactional storage write: size-check, persist, then commit memory.
    fn update_storage(&mut self, key: String, value: Option<Json>) -> Result<(), String> {
        let mut next = self.storage.clone();
        match value {
            Some(value) => {
                next.insert(key, value);
            }
            None => {
                next.remove(&key);
            }
        }
        let serialized = serde_json::to_vec(&next)
            .map_err(|error| format!("cannot serialize storage: {error}"))?;
        if serialized.len() > STORAGE_LIMIT_BYTES {
            return Err("Storage full".into());
        }
        if let Some(dir) = &self.data_dir {
            persist_storage(dir, &next)?;
        }
        self.storage = next;
        Ok(())
    }

    fn clear_storage(&mut self) -> Result<(), String> {
        let next = BTreeMap::new();
        if let Some(dir) = &self.data_dir {
            persist_storage(dir, &next)?;
        }
        self.storage = next;
        Ok(())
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

fn persist_storage(dir: &Path, storage: &BTreeMap<String, Json>) -> Result<(), String> {
    let bytes = serde_json::to_vec(storage)
        .map_err(|error| format!("cannot serialize storage: {error}"))?;
    fs::create_dir_all(dir).map_err(|error| format!("cannot create storage directory: {error}"))?;
    let final_path = dir.join(STORAGE_FILE_NAME);
    let temp_path = dir.join("storage.json.tmp");
    fs::write(&temp_path, &bytes)
        .map_err(|error| format!("cannot write storage temp file: {error}"))?;
    if let Err(error) = fs::rename(&temp_path, &final_path) {
        // Windows may refuse to replace an existing destination with a plain
        // rename. Removing the destination makes the best effort to complete
        // the write; on Unix the rename above is atomic.
        if final_path.exists() {
            fs::remove_file(&final_path)
                .map_err(|error| format!("cannot replace storage: {error}"))?;
            fs::rename(&temp_path, &final_path)
                .map_err(|error| format!("cannot rename storage: {error}"))?;
        } else {
            return Err(format!("cannot rename storage: {error}"));
        }
    }
    Ok(())
}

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
                    if !state.manifest.permissions.storage {
                        None
                    } else {
                        state.storage.get(&key).cloned()
                    }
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
                    if !state.manifest.permissions.storage {
                        Vec::new()
                    } else {
                        state.storage.keys().cloned().collect()
                    }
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
                let permissions = {
                    let state = lock_state(&state)?;
                    state.manifest.permissions.clone()
                };
                let response = http::request(&permissions, request).map_err(runtime_error)?;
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
