//! The Luau VM and public runtime API.

use crate::PluginError;
use crate::budget::Budget;
use crate::host::{HostRateLimitError, HostState, LogEntry, install_host};
use crate::http::{self, HttpRequest};
use crate::manifest::{Manifest, Permissions, validate_manifest};
use crate::package::PluginSource;
use crate::rate_limit;
use crate::value::{DataLimits, json_to_lua, lua_to_json};
use mlua::{Function, Lua, LuaOptions, MultiValue, StdLib, Table, Value, VmState};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Per-call execution limits.
///
/// The default follows the documented Lazer scale: 250,000 budget units
/// (one per Luau interrupt callback, a deliberately permissive approximation
/// of VM work) and 40 seconds wall-clock per call. Entry bootstrapping uses
/// the same budget. Tests may pass smaller values; `memory_limit_bytes` 0
/// disables the allocator limit.
#[derive(Clone, Debug)]
pub struct RuntimeLimits {
    /// Approximate instruction budget, charged one unit per Luau interrupt.
    pub max_instructions: u64,
    /// Wall-clock budget for one call (and for entry bootstrapping).
    pub wall_timeout: Duration,
    /// Luau allocator limit; 0 disables the limit.
    pub memory_limit_bytes: usize,
    /// Maximum entries in one table crossing the plugin boundary.
    pub max_table_entries: usize,
    /// Maximum nesting depth for data crossing the plugin boundary.
    pub max_depth: usize,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        Self {
            max_instructions: 250_000,
            wall_timeout: Duration::from_secs(40),
            memory_limit_bytes: 64 * 1024 * 1024,
            max_table_entries: 100_000,
            max_depth: 48,
        }
    }
}

/// Options for [`PluginRuntime::with_options`].
#[derive(Clone, Debug, Default)]
pub struct RuntimeOptions {
    /// Directory in which the plugin's own `storage.json` is kept. `None`
    /// means storage exists only in memory for this runtime's lifetime.
    pub data_dir: Option<PathBuf>,
    /// Per-call budgets and data-boundary limits.
    pub limits: RuntimeLimits,
}

struct StreamSink<'a, R, C>
where
    R: FnMut(u16, &BTreeMap<String, String>) -> Result<(), String>,
    C: FnMut(&[u8]) -> Result<(), String>,
{
    on_response: &'a mut R,
    on_chunk: &'a mut C,
    bytes: u64,
}

impl<R, C> http::ResponseSink for StreamSink<'_, R, C>
where
    R: FnMut(u16, &BTreeMap<String, String>) -> Result<(), String>,
    C: FnMut(&[u8]) -> Result<(), String>,
{
    fn on_response(
        &mut self,
        status: u16,
        headers: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        (self.on_response)(status, headers)
    }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), String> {
        (self.on_chunk)(chunk)?;
        self.bytes = self.bytes.saturating_add(chunk.len() as u64);
        Ok(())
    }
}

/// Stream a resolved media URL through the same HTTPS transport and manifest
/// allow-list policy as [`PluginRuntime::download_media`], forwarding chunks
/// to `on_chunk` instead of buffering the whole response in memory.
///
/// This legacy wrapper carries no plugin id, so it is not paced by the
/// per-plugin limiter. New callers should use
/// [`download_media_stream_for_plugin`].
pub fn download_media_stream(
    permissions: &Permissions,
    url: &str,
    headers: BTreeMap<String, String>,
    max_bytes: usize,
    on_response: impl FnMut(u16, &BTreeMap<String, String>) -> Result<(), String>,
    on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, PluginError> {
    download_media_stream_inner(
        None,
        permissions,
        url,
        headers,
        max_bytes,
        on_response,
        on_chunk,
    )
}

/// Same transport, policy and streaming behavior as [`download_media_stream`],
/// but participates in the host-side per-plugin rate limiter for `plugin_id`
/// (the plugin's `manifest.id`) and counts upstream HTTP 429 responses for it.
///
/// The request waits for a concurrency slot and token up to the limiter's
/// configured bounded wait. If it still cannot start, it fails with
/// `PluginError::Network("plugin request rate limited: ...")` without opening
/// a connection.
pub fn download_media_stream_for_plugin(
    plugin_id: &str,
    permissions: &Permissions,
    url: &str,
    headers: BTreeMap<String, String>,
    max_bytes: usize,
    on_response: impl FnMut(u16, &BTreeMap<String, String>) -> Result<(), String>,
    on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, PluginError> {
    download_media_stream_inner(
        Some(plugin_id),
        permissions,
        url,
        headers,
        max_bytes,
        on_response,
        on_chunk,
    )
}

fn download_media_stream_inner(
    plugin_id: Option<&str>,
    permissions: &Permissions,
    url: &str,
    headers: BTreeMap<String, String>,
    max_bytes: usize,
    mut on_response: impl FnMut(u16, &BTreeMap<String, String>) -> Result<(), String>,
    mut on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, PluginError> {
    let _permit = match plugin_id {
        Some(plugin_id) => Some(rate_limit::acquire_bounded(plugin_id)?),
        None => None,
    };
    let mut record_status = |status: u16, headers: &BTreeMap<String, String>| {
        if let Some(plugin_id) = plugin_id {
            rate_limit::record_upstream_status(plugin_id, status);
        }
        on_response(status, headers)
    };
    let request = HttpRequest {
        url: url.to_string(),
        method: "GET".to_string(),
        headers,
        body: Vec::new(),
    };
    let mut sink = StreamSink {
        on_response: &mut record_status,
        on_chunk: &mut on_chunk,
        bytes: 0,
    };
    let (status, _headers) =
        http::request_stream_limited(permissions, request, max_bytes, &mut sink)
            .map_err(PluginError::Network)?;
    if !(200..300).contains(&status) {
        return Err(PluginError::Network(format!(
            "media request returned HTTP {status}"
        )));
    }
    Ok(sink.bytes)
}

struct Vm {
    lua: Lua,
    entry: Table,
}

/// A single plugin VM. Calls are synchronous and serial.
///
/// The runtime owns a Luau state created with only safe base libraries (no
/// io/os/package/debug/dynamic loading/print), a frozen `host` table and a
/// package-local `require`. On a timeout the VM is dropped and lazily rebuilt
/// before the next call; host storage and captured logs survive the rebuild.
pub struct PluginRuntime {
    source: PluginSource,
    limits: RuntimeLimits,
    host_state: Arc<Mutex<HostState>>,
    budget: Arc<Budget>,
    vm: Option<Vm>,
}

impl PluginRuntime {
    /// Create a runtime with default limits and in-memory storage.
    pub fn new(source: &PluginSource) -> Result<Self, PluginError> {
        Self::with_options(source, RuntimeOptions::default())
    }

    /// Create a runtime with explicit storage directory and execution limits.
    ///
    /// Loading `storage.json` (when storage is permitted and `data_dir` is
    /// set) and bootstrapping the entry both happen here.
    pub fn with_options(
        source: &PluginSource,
        options: RuntimeOptions,
    ) -> Result<Self, PluginError> {
        validate_manifest(&source.manifest)?;
        let host_state = Arc::new(Mutex::new(HostState::new(
            source.manifest.clone(),
            options.data_dir.clone(),
        )?));
        let budget = Arc::new(Budget::new(options.limits.max_instructions));
        let mut runtime = Self {
            source: source.clone(),
            limits: options.limits,
            host_state,
            budget,
            vm: None,
        };
        runtime.ensure_vm()?;
        Ok(runtime)
    }

    /// Convenience for [`RuntimeOptions`] with only `data_dir` set.
    pub fn with_data_dir(source: &PluginSource, data_dir: PathBuf) -> Result<Self, PluginError> {
        Self::with_options(
            source,
            RuntimeOptions {
                data_dir: Some(data_dir),
                ..RuntimeOptions::default()
            },
        )
    }

    /// The manifest this runtime was constructed from.
    pub fn manifest(&self) -> &Manifest {
        &self.source.manifest
    }

    /// The validated package this runtime was built from, including any
    /// host-stripped network permissions. Used to start an isolated lookup
    /// worker without sharing the live VM.
    pub fn source(&self) -> PluginSource {
        self.source.clone()
    }

    fn data_limits(&self) -> DataLimits {
        DataLimits::new(self.limits.max_depth, self.limits.max_table_entries)
    }

    fn ensure_vm(&mut self) -> Result<(), PluginError> {
        if self.vm.is_none() {
            self.vm = Some(self.build_vm()?);
        }
        Ok(())
    }

    fn build_vm(&self) -> Result<Vm, PluginError> {
        let libs = StdLib::COROUTINE
            | StdLib::TABLE
            | StdLib::STRING
            | StdLib::UTF8
            | StdLib::MATH
            | StdLib::BIT
            | StdLib::BUFFER
            | StdLib::VECTOR;
        let lua = Lua::new_with(libs, LuaOptions::default()).map_err(lua_error)?;
        if self.limits.memory_limit_bytes > 0 {
            // Best effort: Luau's allocator supports a hard memory limit. If a
            // future mlua build cannot apply it, keep running with the other
            // budgets rather than failing plugin load.
            let _ = lua.set_memory_limit(self.limits.memory_limit_bytes);
        }
        let interrupt_budget = Arc::clone(&self.budget);
        lua.set_interrupt(move |_| {
            if interrupt_budget.charge() {
                Err(mlua::Error::RuntimeError(
                    "plugin execution budget exceeded".into(),
                ))
            } else {
                Ok(VmState::Continue)
            }
        });

        let globals = lua.globals();
        for name in [
            "io",
            "os",
            "package",
            "debug",
            "dofile",
            "loadfile",
            "load",
            "loadstring",
            "print",
            "getfenv",
            "setfenv",
        ] {
            globals.set(name, Value::Nil).map_err(lua_error)?;
        }
        self.install_require(&lua).map_err(lua_error)?;
        let resources = Arc::new(self.source.resources.clone());
        install_host(
            &lua,
            &self.host_state,
            resources,
            Arc::clone(&self.budget),
            self.data_limits(),
        )
        .map_err(lua_error)?;

        self.budget.arm(self.limits.wall_timeout);
        let entry_value: Value = lua
            .load(&self.source.entry_source)
            .set_name(&self.source.manifest.entry)
            .eval()
            .map_err(|error| self.execution_error("startup", error))?;
        let entry = match entry_value {
            Value::Table(table) => table,
            other => {
                return Err(PluginError::Entry(format!(
                    "Entry must return a table, got {}",
                    other.type_name()
                )));
            }
        };
        let call: Value = entry
            .get("call")
            .map_err(|error| self.execution_error("startup", error))?;
        if !matches!(call, Value::Function(_)) {
            return Err(PluginError::Entry(
                "plugin entry table is missing a function named `call`".into(),
            ));
        }
        if self.budget.check_deadline() {
            return Err(self.timeout_error("startup"));
        }
        Ok(Vm { lua, entry })
    }

    fn execution_error(&self, context: &str, error: mlua::Error) -> PluginError {
        if self.budget.exhausted() {
            self.timeout_error(context)
        } else {
            lua_error(error)
        }
    }

    fn timeout_error(&self, context: &str) -> PluginError {
        let reason = self.budget.reason();
        if reason.is_empty() {
            PluginError::Timeout(format!("plugin {context} timed out"))
        } else {
            PluginError::Timeout(format!("plugin {context} timed out: {reason}"))
        }
    }

    fn install_require(&self, lua: &Lua) -> mlua::Result<()> {
        let modules: Arc<BTreeMap<String, String>> = Arc::new(self.source.modules.clone());
        let cache = lua.create_table()?;
        lua.set_named_registry_value("lilt.require.cache", cache)?;
        let require = lua.create_function(move |lua, name: String| {
            let cache: Table = lua.named_registry_value("lilt.require.cache")?;
            let cached: Value = cache.get(name.as_str())?;
            if !cached.is_nil() {
                return Ok(cached);
            }
            let Some(source) = modules.get(&name) else {
                return Err(mlua::Error::RuntimeError(format!("unknown module: {name}")));
            };
            let value: Value = lua.load(source).set_name(format!("@{name}.lua")).eval()?;
            // Lazer: a module with no return value (nil) loads as `true`.
            let value = if value.is_nil() {
                Value::Boolean(true)
            } else {
                value
            };
            cache.set(name.as_str(), value.clone())?;
            Ok(value)
        })?;
        lua.globals().set("require", require)?;
        Ok(())
    }

    /// Call the plugin's `call(operation, args)` entry point.
    ///
    /// `args` and the returned value are plain JSON data. A Lua error maps to
    /// [`PluginError::Lua`]; a value that violates the data boundary maps to
    /// [`PluginError::Result`]; an exhausted budget maps to
    /// [`PluginError::Timeout`] and drops the VM for a rebuild.
    pub fn call(&mut self, operation: &str, args: Json) -> Result<Json, PluginError> {
        self.ensure_vm()?;
        let limits = self.data_limits();
        self.budget.arm(self.limits.wall_timeout);

        let outcome: Result<Value, PluginError> = {
            let vm = self.vm.as_ref().expect("ensure_vm just created the VM");
            let call: Function = vm.entry.get("call").map_err(lua_error)?;
            let lua_args = json_to_lua(&vm.lua, &args, limits)
                .map_err(|error| PluginError::Result(format!("args: {error}")))?;
            call.call::<Value>((operation, lua_args))
                .map_err(map_lua_call_error)
        };

        match outcome {
            Ok(value) => {
                if self.budget.check_deadline() {
                    let error = self.timeout_error(operation);
                    self.vm = None;
                    return Err(error);
                }
                lua_to_json(value, limits)
                    .map_err(|error| PluginError::Result(format!("result: {error}")))
            }
            Err(error) => {
                if self.budget.exhausted() {
                    let error = self.timeout_error(operation);
                    self.vm = None;
                    Err(error)
                } else {
                    Err(error)
                }
            }
        }
    }

    /// Call `describe` with an empty args object.
    pub fn describe(&mut self) -> Result<Json, PluginError> {
        self.call("describe", json!({}))
    }

    /// Call `search` with `platform`, `query`, `limit` and `offset` args.
    pub fn search(
        &mut self,
        provider: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "search",
            json!({
                "platform": provider,
                "query": query,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `search` asking the gateway for song results only.
    pub fn search_songs(
        &mut self,
        provider: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "search",
            json!({
                "platform": provider,
                "query": query,
                "limit": limit,
                "offset": offset,
                "types": ["songs"],
            }),
        )
    }

    /// Call `search` asking the gateway for artist results only.
    pub fn search_artists(
        &mut self,
        provider: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "search",
            json!({
                "platform": provider,
                "query": query,
                "limit": limit,
                "offset": offset,
                "types": ["artists"],
            }),
        )
    }

    /// Call `search` asking the gateway for album results only.
    pub fn search_albums(
        &mut self,
        provider: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "search",
            json!({
                "platform": provider,
                "query": query,
                "limit": limit,
                "offset": offset,
                "types": ["albums"],
            }),
        )
    }

    /// Call `artistSongs` for one paged slice of a remote artist's catalog.
    pub fn artist_songs(
        &mut self,
        provider: &str,
        id: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "artistSongs",
            json!({
                "platform": provider,
                "id": id,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `artistAlbums` for one paged slice of a remote artist's albums.
    pub fn artist_albums(
        &mut self,
        provider: &str,
        id: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "artistAlbums",
            json!({
                "platform": provider,
                "id": id,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `albumSongs` for one paged slice of a remote album's tracks.
    pub fn album_songs(
        &mut self,
        provider: &str,
        id: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "albumSongs",
            json!({
                "platform": provider,
                "id": id,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `playlists` for one paged slice of the signed-in account's
    /// playlists. Capabilities and payload fields stay gateway-defined.
    pub fn playlists(
        &mut self,
        provider: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "playlists",
            json!({
                "platform": provider,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `playlistSongs` for one paged slice of a remote playlist.
    pub fn playlist_songs(
        &mut self,
        provider: &str,
        id: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Json, PluginError> {
        self.call(
            "playlistSongs",
            json!({
                "platform": provider,
                "id": id,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    /// Call `lyrics` with `platform` and `id` args.
    pub fn lyrics(&mut self, provider: &str, id: &str) -> Result<Json, PluginError> {
        self.call("lyrics", json!({"platform": provider, "id": id}))
    }

    /// Call `stream` with `platform`, `id` and `quality` args.
    pub fn stream(&mut self, provider: &str, id: &str, quality: &str) -> Result<Json, PluginError> {
        self.call(
            "stream",
            json!({"platform": provider, "id": id, "quality": quality}),
        )
    }

    /// Fetch a resolved media URL through the same HTTPS transport and
    /// manifest allow-list used by `host.http`.
    ///
    /// This is a backend helper for caching playback bytes, not a Lua API: it
    /// takes explicit headers (for example the short-lived `stream.headers`),
    /// caps the response at `max_bytes`, and requires a 2xx result. It never
    /// stores the URL or headers anywhere.
    pub fn download_media(
        &self,
        url: &str,
        headers: BTreeMap<String, String>,
        max_bytes: usize,
    ) -> Result<Vec<u8>, PluginError> {
        let plugin_id = self.source.manifest.id.as_str();
        let _permit = rate_limit::acquire_bounded(plugin_id)?;
        let response = http::request_limited(
            &self.source.manifest.permissions,
            HttpRequest {
                url: url.to_string(),
                method: "GET".to_string(),
                headers,
                body: Vec::new(),
            },
            max_bytes,
        )
        .map_err(PluginError::Network)?;
        rate_limit::record_upstream_status(plugin_id, response.status);
        if !(200..300).contains(&response.status) {
            return Err(PluginError::Network(format!(
                "media request returned HTTP {}",
                response.status
            )));
        }
        Ok(response.body)
    }

    /// Evaluate a Lua snippet in this plugin's VM for the in-app console.
    ///
    /// Installs a temporary `print` that collects lines, evaluates the chunk
    /// under the same budgets as plugin calls, and restores globals afterward.
    /// Printed lines and a non-nil return value are returned as text. A timeout
    /// drops the VM so the next plugin call rebuilds it cleanly.
    pub fn eval_console(&mut self, source: &str) -> Result<String, PluginError> {
        self.ensure_vm()?;
        let limits = self.data_limits();
        self.budget.arm(self.limits.wall_timeout);
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let outcome: Result<String, PluginError> = {
            let vm = self.vm.as_ref().expect("ensure_vm just created the VM");
            let sink = Arc::clone(&lines);
            let print = vm
                .lua
                .create_function(move |lua, args: MultiValue| {
                    let tostring: Function = lua.globals().get("tostring")?;
                    let mut parts = Vec::new();
                    for arg in args {
                        parts.push(tostring.call::<String>(arg)?);
                    }
                    sink.lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .push(parts.join("\t"));
                    Ok(())
                })
                .map_err(lua_error)?;
            let globals = vm.lua.globals();
            globals.set("print", print).map_err(lua_error)?;
            let result: mlua::Result<Value> = vm.lua.load(source).set_name("=lua console").eval();
            let restore = globals.set("print", Value::Nil).map_err(lua_error);
            restore?;
            match result {
                Ok(value) => {
                    let formatted = console_format(&vm.lua, value, limits);
                    let mut output = lines
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .join("\n");
                    if !formatted.is_empty() {
                        if !output.is_empty() {
                            output.push('\n');
                        }
                        output.push_str(&formatted);
                    }
                    Ok(output)
                }
                Err(error) => {
                    if self.budget.exhausted() {
                        Err(self.timeout_error("console"))
                    } else {
                        Err(map_lua_call_error(error))
                    }
                }
            }
        };
        if self.budget.exhausted() || self.budget.check_deadline() {
            let error = outcome
                .err()
                .unwrap_or_else(|| self.timeout_error("console"));
            self.vm = None;
            return Err(error);
        }
        outcome
    }

    /// Take and clear captured `host.log` entries (oldest first).
    pub fn take_logs(&mut self) -> Vec<LogEntry> {
        let mut state = self
            .host_state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        std::mem::take(&mut state.logs).into_iter().collect()
    }
}

fn lua_error(error: mlua::Error) -> PluginError {
    PluginError::Lua(error.to_string())
}

/// Unwrap a host rate-limit rejection raised inside a Rust callback
/// (`host.http`) so callers see the same explicit error class and message as
/// the media download helpers instead of an opaque Lua error.
fn map_lua_call_error(error: mlua::Error) -> PluginError {
    let mut current = &error;
    loop {
        match current {
            mlua::Error::CallbackError { cause, .. } => current = cause.as_ref(),
            mlua::Error::ExternalError(inner) => {
                if let Some(rate_limited) = inner.downcast_ref::<HostRateLimitError>() {
                    return PluginError::Network(rate_limited.0.clone());
                }
                break;
            }
            _ => break,
        }
    }
    lua_error(error)
}

fn console_format(lua: &Lua, value: Value, limits: DataLimits) -> String {
    match &value {
        Value::Nil => String::new(),
        Value::Boolean(boolean) => boolean.to_string(),
        Value::Integer(integer) => integer.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.to_string_lossy(),
        _ => {
            if let Ok(json) = lua_to_json(value.clone(), limits) {
                return serde_json::to_string(&json).unwrap_or_default();
            }
            lua.globals()
                .get::<Function>("tostring")
                .and_then(|tostring| tostring.call::<String>(value))
                .unwrap_or_else(|_| "<unprintable>".into())
        }
    }
}
