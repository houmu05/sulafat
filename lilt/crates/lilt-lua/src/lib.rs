//! The Luau-facing side of music platform plugins.
//!
//! This cut implements the local, side-effect-free contract only:
//! manifest validation, the `call(operation, args)` entry point and
//! table/JSON conversion. Network and storage capabilities are passed in by
//! the engine through a host object boundary; no socket or filesystem API is
//! exposed to a plugin.

use mlua::{Lua, LuaSerdeExt, Table, Value};
use serde::Deserialize;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Component, Path};
use thiserror::Error;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub entry: String,
    #[serde(default)]
    pub permissions: Permissions,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Permissions {
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub media: Vec<String>,
    #[serde(default)]
    pub storage: bool,
}

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("manifest: {0}")]
    Manifest(String),
    #[error("entry: {0}")]
    Entry(String),
    #[error("plugin API must be version 1, got {0}")]
    ApiVersion(u32),
    #[error("luau: {0}")]
    Lua(String),
    #[error("plugin returned: {0}")]
    Result(String),
}

fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn validate_manifest(manifest: &Manifest) -> Result<(), PluginError> {
    if !valid_segment(&manifest.id) {
        return Err(PluginError::Manifest("id has invalid characters".into()));
    }
    if !manifest.id.split('.').all(valid_segment) {
        return Err(PluginError::Manifest(
            "id must be dot-separated ASCII segments".into(),
        ));
    }
    if manifest.name.trim().is_empty() || manifest.version.trim().is_empty() {
        return Err(PluginError::Manifest(
            "name and version must not be empty".into(),
        ));
    }
    if manifest.api_version != 1 {
        return Err(PluginError::ApiVersion(manifest.api_version));
    }
    let normalized_entry = manifest.entry.replace('\\', "/");
    let entry = Path::new(&normalized_entry);
    if entry.is_absolute()
        || entry
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        || manifest.entry.contains('\\')
    {
        return Err(PluginError::Entry(
            "entry must be a relative forward-slash Lua file".into(),
        ));
    }
    if !manifest.entry.ends_with(".lua") {
        return Err(PluginError::Entry("entry must end in .lua".into()));
    }
    Ok(())
}

#[derive(Clone)]
pub struct PluginSource {
    pub manifest: Manifest,
    pub entry_source: String,
}

impl PluginSource {
    pub fn load_dir(root: &Path) -> Result<Self, PluginError> {
        let text = std::fs::read_to_string(root.join("manifest.json"))
            .map_err(|e| PluginError::Manifest(e.to_string()))?;
        let manifest: Manifest =
            serde_json::from_str(&text).map_err(|e| PluginError::Manifest(e.to_string()))?;
        validate_manifest(&manifest)?;
        let entry_source = std::fs::read_to_string(root.join(&manifest.entry))
            .map_err(|e| PluginError::Entry(e.to_string()))?;
        Ok(Self {
            manifest,
            entry_source,
        })
    }
}

/// A single plugin VM. Operations are synchronous and serial; the engine runs
/// each plugin on its own worker so a slow platform never blocks the UI.
pub struct PluginRuntime {
    lua: Lua,
    entry: Table,
    manifest: Manifest,
}

impl PluginRuntime {
    pub fn new(source: &PluginSource) -> Result<Self, PluginError> {
        validate_manifest(&source.manifest)?;
        let lua = Lua::new();
        let host = lua.create_table().map_err(lua_error)?;
        host.set(
            "log",
            lua.create_function(
                |_, (_level, _message, _fields): (String, String, Option<Value>)| Ok(()),
            )
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;
        host.set(
            "json_decode",
            lua.create_function(|lua, text: String| {
                let value: serde_json::Value =
                    serde_json::from_str(&text).map_err(mlua::Error::external)?;
                lua.to_value(&value)
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;
        host.set(
            "json_encode",
            lua.create_function(|lua, value: Value| {
                let json: serde_json::Value =
                    lua.from_value(value).map_err(mlua::Error::external)?;
                serde_json::to_string(&json).map_err(mlua::Error::external)
            })
            .map_err(lua_error)?,
        )
        .map_err(lua_error)?;
        lua.globals().set("host", host).map_err(lua_error)?;
        let entry: Table = lua
            .load(&source.entry_source)
            .set_name(&source.manifest.entry)
            .eval()
            .map_err(lua_error)?;
        if let Value::Function(_) = entry.get::<Value>("call").map_err(lua_error)? {
            // required dispatcher exists
        } else {
            return Err(PluginError::Entry(
                "entry must return a table with call(operation, args)".into(),
            ));
        }
        Ok(Self {
            lua,
            entry,
            manifest: source.manifest.clone(),
        })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn call(
        &self,
        operation: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PluginError> {
        let call: mlua::Function = self.entry.get("call").map_err(lua_error)?;
        let args = self.lua.to_value(&args).map_err(lua_error)?;
        let result: Value = call.call((operation, args)).map_err(lua_error)?;
        self.lua.from_value(result).map_err(lua_error)
    }

    pub fn describe(&self) -> Result<serde_json::Value, PluginError> {
        self.call("describe", json!({}))
    }

    pub fn search(
        &self,
        provider: &str,
        query: &str,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<serde_json::Value, PluginError> {
        self.call(
            "search",
            json!({"provider": provider, "query": query, "cursor": cursor, "limit": limit}),
        )
    }

    pub fn resolve(&self, provider: &str, item_id: &str) -> Result<serde_json::Value, PluginError> {
        self.call("resolve", json!({"provider": provider, "id": item_id}))
    }
}

fn lua_error(error: mlua::Error) -> PluginError {
    PluginError::Lua(error.to_string())
}

// --- Network egress policy -------------------------------------------------
//
// Pure, socket-free rules the host HTTP client applies *after* DNS resolution
// and *before* connecting. Splitting `network` (API) from `media` (audio/cover)
// matches the permission model in the plan; the IP guard is the SSRF /
// DNS-rebinding defence and must be checked against every resolved address.

/// Which capability list a plugin host access is checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessKind {
    /// JSON/API calls over the `network` permission.
    Network,
    /// Audio and cover-art streaming over the `media` permission.
    Media,
}

/// Request headers stripped when a redirect crosses to a different origin, so a
/// plugin's credentials never leak to a host it was not granted.
pub const CROSS_ORIGIN_STRIP_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "cookie2",
    "x-api-key",
];

impl Permissions {
    /// True when `host` is covered by the allow-list for `kind`. Matching is
    /// case-insensitive and a leading `*.` allows sub-domains at a label
    /// boundary: `*.example.com` matches `api.example.com` but neither the apex
    /// `example.com` nor a look-alike such as `notexample.com`.
    pub fn allows_host(&self, host: &str, kind: AccessKind) -> bool {
        let list = match kind {
            AccessKind::Network => &self.network,
            AccessKind::Media => &self.media,
        };
        let host = normalize_host(host);
        if host.is_empty() {
            return false;
        }
        list.iter()
            .any(|pattern| host_matches(&normalize_host(pattern), &host))
    }
}

fn normalize_host(value: &str) -> String {
    value.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn host_matches(pattern: &str, host: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    match pattern.strip_prefix("*.") {
        Some(suffix) if !suffix.is_empty() => {
            host.len() > suffix.len() + 1
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
        }
        _ => pattern == host,
    }
}

/// True only for globally-routable unicast addresses. Every non-global range is
/// rejected so a plugin cannot reach loopback, the LAN, cloud metadata endpoints
/// (169.254.169.254) or benchmark/reserved space. IPv4-mapped and Teredo IPv6
/// forms are decoded and re-checked against the IPv4 rules.
pub fn is_public_ip(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
    {
        return false;
    }
    // Ranges std does not label that must still be blocked.
    const BLOCKED: &[(u32, u32)] = &[
        (0x0000_0000, 8),  // 0.0.0.0/8 "this network"
        (0x6440_0000, 10), // 100.64.0.0/10 CGNAT / shared space
        (0xC000_0000, 24), // 192.0.0.0/24 IETF protocol assignments
        (0xC612_0000, 15), // 198.18.0.0/15 benchmarking
        (0xF000_0000, 4),  // 240.0.0.0/4 reserved for future use
    ];
    let n = u32::from(ip);
    for &(base, prefix) in BLOCKED {
        let mask = u32::MAX << (32 - prefix);
        if n & mask == base & mask {
            return false;
        }
    }
    true
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return false;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    let seg = ip.segments();
    if seg[0] == 0x2001 && seg[1] == 0x0000 {
        return false; // Teredo 2001::/32 (may tunnel to a private IPv4)
    }
    if (seg[0] & 0xfe00) == 0xfc00 {
        return false; // unique-local fc00::/7
    }
    if (seg[0] & 0xffc0) == 0xfe80 {
        return false; // link-local fe80::/10
    }
    if seg[0] == 0x2001 && seg[1] == 0x0db8 {
        return false; // documentation 2001:db8::/32
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        Manifest {
            id: "org.example.fixture".into(),
            name: "Fixture".into(),
            version: "0.1.0".into(),
            api_version: 1,
            entry: "main.lua".into(),
            permissions: Permissions::default(),
        }
    }

    #[test]
    fn manifest_rejects_traversal_and_wrong_api() {
        let mut bad = manifest();
        bad.entry = "../outside.lua".into();
        assert!(validate_manifest(&bad).is_err());
        let mut wrong = manifest();
        wrong.api_version = 2;
        assert!(matches!(
            validate_manifest(&wrong),
            Err(PluginError::ApiVersion(2))
        ));
        let mut escape = manifest();
        escape.id = "../evil".into();
        assert!(validate_manifest(&escape).is_err());
        assert!(validate_manifest(&manifest()).is_ok());
    }

    #[test]
    fn luau_plugin_dispatches_describe_and_search() {
        let source = PluginSource {
            manifest: manifest(),
            entry_source: r#"
                return {
                  call = function(operation, args)
                    if operation == "describe" then
                      return { providers = { { id = "demo", name = "演示平台", capabilities = { "search" } } } }
                    elseif operation == "search" then
                      return { items = { { id = "night", title = "夜曲", artists = { "周杰伦" }, durationMs = 90000 } }, nextCursor = nil }
                    elseif operation == "resolve" then
                      return { url = "https://media.example/night", expiresAt = 0 }
                    end
                    error("unknown operation: " .. tostring(operation))
                  end
                }
            "#.into(),
        };
        let runtime = PluginRuntime::new(&source).unwrap();
        let described = runtime.describe().unwrap();
        assert_eq!(described["providers"][0]["name"], "演示平台");
        let found = runtime.search("demo", "夜曲", None, 20).unwrap();
        assert_eq!(found["items"][0]["title"], "夜曲");
        let stream = runtime.resolve("demo", "night").unwrap();
        assert_eq!(stream["url"], "https://media.example/night");
    }

    #[test]
    fn host_json_encodes_and_decodes_through_plugin() {
        let source = PluginSource {
            manifest: manifest(),
            entry_source: r#"
                return {
                  call = function(operation, args)
                    if operation == "encode" then
                      return host.json_encode({ title = "夜曲", tags = { "a", "b" } })
                    elseif operation == "decode" then
                      return host.json_decode(args.payload).title
                    end
                    error("unknown operation: " .. tostring(operation))
                  end
                }
            "#
            .into(),
        };
        let runtime = PluginRuntime::new(&source).unwrap();

        let encoded = runtime.call("encode", json!({})).unwrap();
        let encoded_str = encoded.as_str().expect("json_encode returns a string");
        let parsed: serde_json::Value = serde_json::from_str(encoded_str).expect("valid JSON");
        assert_eq!(parsed["title"].as_str(), Some("夜曲"));
        assert_eq!(parsed["tags"][1].as_str(), Some("b"));

        let decoded = runtime
            .call("decode", json!({"payload": "{\"title\":\"晴天\"}"}))
            .unwrap();
        assert_eq!(decoded.as_str(), Some("晴天"));
    }

    fn perms(network: &[&str], media: &[&str]) -> Permissions {
        Permissions {
            network: network.iter().map(|s| s.to_string()).collect(),
            media: media.iter().map(|s| s.to_string()).collect(),
            storage: false,
        }
    }

    #[test]
    fn host_allow_list_matches_exact_and_wildcard_at_label_boundary() {
        let p = perms(
            &["api.example.com", "*.cdn.example.org"],
            &["media.example.com"],
        );
        assert!(p.allows_host("api.example.com", AccessKind::Network));
        assert!(
            p.allows_host("API.Example.COM", AccessKind::Network),
            "case-insensitive"
        );
        assert!(!p.allows_host("example.com", AccessKind::Network));
        assert!(!p.allows_host("evil.com", AccessKind::Network));
        assert!(p.allows_host("a.cdn.example.org", AccessKind::Network));
        assert!(p.allows_host("deep.a.cdn.example.org", AccessKind::Network));
        assert!(
            !p.allows_host("cdn.example.org", AccessKind::Network),
            "apex not covered by *."
        );
        assert!(
            !p.allows_host("xcdn.example.org", AccessKind::Network),
            "no look-alike suffix"
        );
        assert!(p.allows_host("media.example.com", AccessKind::Media));
        assert!(
            !p.allows_host("api.example.com", AccessKind::Media),
            "network != media list"
        );
        assert!(!p.allows_host("", AccessKind::Network));
    }

    #[test]
    fn public_ip_guard_blocks_local_and_reserved_ranges() {
        for s in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "2606:2800:220:1:248:1893:25c8:1946",
        ] {
            assert!(
                is_public_ip(s.parse::<IpAddr>().unwrap()),
                "{s} should be allowed"
            );
        }
        let blocked = [
            "127.0.0.1",
            "10.0.0.5",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "255.255.255.255",
            "100.64.0.1",
            "198.18.0.1",
            "240.0.0.1",
            "192.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "::ffff:10.0.0.1",
            "2001:0000:4136:e378:8000:63bf:3fff:fdd2",
        ];
        for s in blocked {
            assert!(
                !is_public_ip(s.parse::<IpAddr>().unwrap()),
                "{s} should be blocked"
            );
        }
    }
}
