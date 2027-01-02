//! Local, sandboxed subset of the Lazer Lua API v1 for Sulafat/Lilt.
//!
//! This crate loads a validated local plugin directory into a Luau VM and
//! exposes the real `call(operation, args)` contract plus a controlled `host`
//! table. It is intentionally **not** a full Lazer implementation:
//!
//! * `host.http` is limited to HTTPS with manifest host allow-listing,
//!   public-IP DNS checks, no automatic redirects and request/response size
//!   limits (Windows WinHTTP, Android `HttpURLConnection` over JNI); other
//!   targets report unavailable,
//! * no socket, websocket, timer, player, UI, filesystem or native-data APIs,
//! * `host.crypto` supports AES-128/192/256 CBC+ECB and rsa_modpow in addition
//!   to md5/sha1/sha256/hmac/base64/xor/zlib; KRC is not implemented,
//! * no data-permission grants are implemented (`host.permissions().granted`
//!   is always empty).
//!
//! What is implemented: manifest schema 1 validation, safe package loading in
//! memory, a package-local cached `require`, execution budgets with VM rebuild,
//! a data-only JSON/Lua boundary, local storage with optional persistence, and
//! read-only package resources. See the public types and [`PluginRuntime`].
//!
//! See `http` for the allow-list, DNS and redirect checks used by the network
//! transport. No socket, timer, player or UI APIs are exposed.

mod budget;
mod crypto;
mod host;
mod http;
mod manifest;
mod md5;
mod package;
mod rate_limit;
mod runtime;
mod value;

#[cfg(test)]
mod runtime_tests;
#[cfg(test)]
mod test_support;

pub use host::LogEntry;
pub use http::{app_https_download, app_https_get, set_fake_ip_allow_198_18};
pub use manifest::{
    AccessKind, CROSS_ORIGIN_STRIP_HEADERS, Manifest, Permissions, PluginKind, is_public_ip,
    normalize_capability_name, validate_manifest,
};
pub use package::PluginSource;
pub use rate_limit::{
    PluginRateLimitMetrics, plugin_rate_limit_metrics, plugin_rate_limit_snapshot,
};
pub use runtime::{
    PluginRuntime, RuntimeLimits, RuntimeOptions, download_media_stream,
    download_media_stream_for_plugin,
};

use thiserror::Error;

/// Errors from manifest validation, package loading or a plugin call.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum PluginError {
    /// Manifest parsing/validation failed (including a missing required field).
    #[error("manifest: {0}")]
    Manifest(String),
    /// Entry or package-layout validation failed.
    #[error("entry: {0}")]
    Entry(String),
    /// `apiVersion` was present but not 1 (a missing field is a Manifest error).
    #[error("plugin API must be version 1, got {0}")]
    ApiVersion(u32),
    /// Host-side network policy, DNS preflight, or transport failure.
    #[error("network: {0}")]
    Network(String),
    /// Lua raised an error (or Luau compilation failed).
    #[error("luau: {0}")]
    Lua(String),
    /// A value could not cross the data boundary (function/userdata/NaN/too
    /// deep/too large/invalid table key/cyclic table).
    #[error("plugin returned: {0}")]
    Result(String),
    /// The instruction or wall-clock budget was exhausted. The VM is rebuilt
    /// before the next call; storage and logs survive.
    #[error("plugin timeout: {0}")]
    Timeout(String),
    /// Persistent storage under `data_dir` could not be loaded or written.
    #[error("storage: {0}")]
    Storage(String),
}
