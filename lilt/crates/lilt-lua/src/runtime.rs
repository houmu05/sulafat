//! The Luau VM and public runtime API.

use crate::PluginError;
use crate::budget::Budget;
use crate::host::{HostState, LogEntry, install_host};
use crate::http::{self, HttpRequest};
use crate::manifest::{Manifest, validate_manifest};
use crate::package::PluginSource;
use crate::value::{DataLimits, json_to_lua, lua_to_json};
use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value, VmState};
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
            call.call::<Value>((operation, lua_args)).map_err(lua_error)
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
        if !(200..300).contains(&response.status) {
            return Err(PluginError::Network(format!(
                "media request returned HTTP {}",
                response.status
            )));
        }
        Ok(response.body)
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
