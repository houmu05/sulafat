//! Manifest schema 1: serde types, validation and pure host-policy helpers.

use crate::PluginError;
use serde::{Deserialize, Serialize};

/// Headers stripped when a redirect crosses an origin boundary. These helpers
/// are pure policy for a future HTTP client; this crate never sends a request.
pub const CROSS_ORIGIN_STRIP_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "cookie2",
    "x-api-key",
];

fn default_entry() -> String {
    "main.lua".to_owned()
}

/// Lazer plugin kind, serialized as `type`. Unknown values are rejected by
/// serde rather than guessed; an omitted `type` is `gateway`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    #[default]
    Gateway,
    Theme,
    Other,
}

/// Plugin manifest schema 1.
///
/// `apiVersion` is intentionally required by serde and must equal 1.
/// Missing optional fields get Lazer-compatible defaults: `entry = main.lua`,
/// `type = gateway`, empty description/author/lists and empty permissions.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// Lowercase identifier: `^[a-z][a-z0-9_.-]{2,79}$`.
    pub id: String,
    /// Display name, non-empty and at most 100 characters.
    pub name: String,
    /// Basic semantic version (`MAJOR.MINOR.PATCH[-pre][+build]`).
    pub version: String,
    /// Must be explicitly present and equal to 1.
    pub api_version: u32,
    #[serde(default = "default_entry")]
    /// Safe relative `.lua` path; defaults to `main.lua`.
    pub entry: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(rename = "type", default)]
    /// `gateway` (default), `theme` or `other`.
    pub kind: PluginKind,
    #[serde(default)]
    /// Required for gateways; matches `^[a-z][a-z0-9_-]{1,39}$` and not `local`.
    pub provider: Option<String>,
    #[serde(default)]
    /// Declared capability names (compare through [`Manifest::has_capability`]).
    pub capabilities: Vec<String>,
    #[serde(default)]
    /// Allowed login modes: `qr`, `sms`, `password`, `cookie`, optional `exportCookie`.
    pub auth: Vec<String>,
    #[serde(default)]
    /// Declared permissions; only storage/resources are granted by this crate.
    pub permissions: Permissions,
}

/// Declared permissions. Only host-side policy uses these; the sandbox never
/// gains filesystem, socket or real HTTP access through a declaration.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Permissions {
    /// HTTPS hosts (or `*.` wildcard / `host:port`) permitted for API traffic.
    #[serde(default)]
    pub network: Vec<String>,
    /// Hosts permitted for audio/artwork traffic.
    #[serde(default)]
    pub media: Vec<String>,
    /// Enables `host.storage_*` for this plugin.
    #[serde(default)]
    pub storage: bool,
    /// Parsed for manifest compatibility; the filesystem sandbox is not implemented.
    #[serde(default)]
    pub filesystem: bool,
    /// Declared data-permission scopes; no data API or grant flow is implemented.
    #[serde(default)]
    pub data: Vec<String>,
}

/// Capability names are compared case-insensitively with `-` and `_` folded.
///
/// For example `listenTogether`, `listen_together` and `listen-together` all
/// normalize to `listentogether`. The manifest keeps the author spelling;
/// this helper produces the key for host policy.
pub fn normalize_capability_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

impl Manifest {
    /// Normalized, de-duplicated capabilities for host-side policy checks.
    pub fn normalized_capabilities(&self) -> Vec<String> {
        let mut result = Vec::new();
        for capability in &self.capabilities {
            let normalized = normalize_capability_name(capability);
            if !result.contains(&normalized) {
                result.push(normalized);
            }
        }
        result
    }

    /// Whether `capability` is declared under any Lazer spelling.
    pub fn has_capability(&self, capability: &str) -> bool {
        let wanted = normalize_capability_name(capability);
        self.capabilities
            .iter()
            .any(|declared| normalize_capability_name(declared) == wanted)
    }
}

/// Built-in subset of the Public Suffix List covering common generic TLDs,
/// two-level country registries and free multi-tenant hosting domains that
/// wildcard (`*.host`) permissions must never cross.
const PUBLIC_SUFFIXES: &[&str] = &[
    "com",
    "org",
    "net",
    "edu",
    "gov",
    "mil",
    "int",
    "io",
    "ai",
    "app",
    "dev",
    "xyz",
    "top",
    "site",
    "online",
    "store",
    "shop",
    "cloud",
    "tech",
    "info",
    "biz",
    "me",
    "tv",
    "cc",
    "us",
    "ca",
    "de",
    "fr",
    "ru",
    "jp",
    "cn",
    "hk",
    "tw",
    "sg",
    "uk",
    "au",
    "nz",
    "in",
    "br",
    "it",
    "nl",
    "se",
    "no",
    "dk",
    "fi",
    "pl",
    "es",
    "ch",
    "at",
    "be",
    "ie",
    "pt",
    "cz",
    "gr",
    "hu",
    "ro",
    "tr",
    "mx",
    "ar",
    "cl",
    "za",
    "eg",
    "il",
    "sa",
    "ae",
    "kr",
    "th",
    "vn",
    "id",
    "my",
    "ph",
    "ac.uk",
    "co.uk",
    "gov.uk",
    "org.uk",
    "net.uk",
    "me.uk",
    "ltd.uk",
    "plc.uk",
    "com.cn",
    "net.cn",
    "org.cn",
    "gov.cn",
    "edu.cn",
    "ac.cn",
    "com.hk",
    "edu.hk",
    "gov.hk",
    "net.hk",
    "org.hk",
    "com.tw",
    "edu.tw",
    "gov.tw",
    "net.tw",
    "org.tw",
    "co.jp",
    "ne.jp",
    "or.jp",
    "go.jp",
    "ac.jp",
    "ad.jp",
    "ed.jp",
    "gr.jp",
    "lg.jp",
    "co.kr",
    "or.kr",
    "go.kr",
    "ac.kr",
    "ne.kr",
    "re.kr",
    "com.au",
    "net.au",
    "org.au",
    "edu.au",
    "gov.au",
    "asn.au",
    "id.au",
    "co.nz",
    "net.nz",
    "org.nz",
    "govt.nz",
    "com.br",
    "net.br",
    "org.br",
    "gov.br",
    "com.mx",
    "com.ar",
    "com.sg",
    "com.my",
    "com.ph",
    "com.vn",
    "co.id",
    "co.th",
    "co.il",
    "co.za",
    "co.in",
    "net.in",
    "org.in",
    "ac.in",
    "gov.in",
    "com.tr",
    "co.tr",
    "com.ua",
    "workers.dev",
    "pages.dev",
    "github.io",
    "gitlab.io",
    "netlify.app",
    "vercel.app",
    "herokuapp.com",
    "appspot.com",
    "blogspot.com",
    "firebaseapp.com",
    "web.app",
    "r2.dev",
    "trycloudflare.com",
    "cloudfront.net",
    "azurewebsites.net",
    "azureedge.net",
    "onrender.com",
    "railway.app",
    "fly.dev",
    "surge.sh",
    "glitch.me",
    "repl.co",
    "duckdns.org",
    "dynv6.net",
    "no-ip.org",
    "ngrok.io",
    "ngrok-free.app",
    "s3.amazonaws.com",
    "amazonaws.com",
    "storage.googleapis.com",
    "githubusercontent.com",
];

/// Registrable domain (eTLD+1) for a concrete host name, using the built-in
/// suffix table. Returns `None` for IP literals, single labels and hosts that
/// are themselves a public suffix.
pub(crate) fn registrable_domain(host: &str) -> Option<String> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 || labels.iter().any(|label| label.is_empty()) {
        return None;
    }
    let mut suffix_len = 1usize;
    for start in 0..labels.len() {
        let candidate = labels[start..].join(".");
        if PUBLIC_SUFFIXES.contains(&candidate.as_str()) {
            suffix_len = labels.len() - start;
            break;
        }
    }
    if labels.len() <= suffix_len {
        return None;
    }
    let start = labels.len() - suffix_len - 1;
    Some(labels[start..].join("."))
}

/// The registrable domain that may receive credential headers (Cookie,
/// Authorization, API keys) for a manifest's allow-list. The first explicit
/// (non-wildcard) network host is treated as the plugin's primary API origin;
/// wildcard entries fall back to the first entry.
pub(crate) fn primary_credential_domain(permissions: &Permissions) -> Option<String> {
    let pick = permissions
        .network
        .iter()
        .find(|entry| !entry.trim_start().starts_with("*."))
        .or_else(|| permissions.network.first())?;
    let host = pick.trim();
    let host = host.split(':').next().unwrap_or(host);
    let host = host.trim_start_matches("*.");
    registrable_domain(host)
}

fn valid_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (3..=80).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..].iter().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
        })
}

fn valid_provider(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=40).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
        && value != "local"
}

fn valid_version(value: &str) -> bool {
    if value.is_empty() || value.len() > 64 || !value.is_ascii() {
        return false;
    }
    let mut rest = value;
    let mut build = None;
    if let Some((before, after)) = rest.split_once('+') {
        if after.is_empty() || after.contains('+') {
            return false;
        }
        build = Some(after);
        rest = before;
    }
    let mut prerelease = None;
    if let Some((before, after)) = rest.split_once('-') {
        prerelease = Some(after);
        rest = before;
    }
    let core: Vec<&str> = rest.split('.').collect();
    if core.len() != 3 || core.iter().any(|part| !valid_numeric_identifier(part)) {
        return false;
    }
    if let Some(pre) = prerelease
        && !valid_version_identifiers(pre, true)
    {
        return false;
    }
    if let Some(build) = build
        && !valid_version_identifiers(build, false)
    {
        return false;
    }
    true
}

fn valid_numeric_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
        && !(value.len() > 1 && value.starts_with('0'))
}

fn valid_version_identifiers(value: &str, prerelease: bool) -> bool {
    if value.is_empty() {
        return false;
    }
    value.split('.').all(|identifier| {
        !identifier.is_empty()
            && identifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !(prerelease
                && identifier.bytes().all(|b| b.is_ascii_digit())
                && identifier.len() > 1
                && identifier.starts_with('0'))
    })
}

/// Safe package-relative path, independent of the host platform.
///
/// Rejects absolute paths, drive prefixes, backslashes, `.`/`..` segments,
/// trailing dots/spaces, control characters and the Windows-forbidden set.
/// The limit is 200 Unicode scalar values.
pub(crate) fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.chars().count() > 200 || path.starts_with('/') {
        return false;
    }
    if path.contains('\\')
        || path.contains(':')
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return false;
    }
    path.split('/').all(|segment| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && !segment.ends_with('.')
            && !segment.ends_with(' ')
    })
}

/// A parsed `host[:port]` / `*.host[:port]` permission entry.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HostPattern {
    wildcard: bool,
    host: String,
    port: Option<u16>,
}

fn parse_host_pattern(input: &str) -> Result<HostPattern, String> {
    if input.is_empty() {
        return Err("empty host pattern".into());
    }
    if input.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("host pattern contains whitespace or control characters".into());
    }
    let (authority, wildcard) = match input.strip_prefix("*.") {
        Some(rest) => (rest, true),
        None => (input, false),
    };
    if authority.contains('*') {
        return Err("wildcard is only allowed as a leading `*.`".into());
    }
    let (host_part, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') {
                return Err("IPv6 literals are not supported in host permissions".into());
            }
            let parsed: u16 = port.parse().map_err(|_| format!("invalid port `{port}`"))?;
            if parsed == 0 {
                return Err("port must be between 1 and 65535".into());
            }
            (host, Some(parsed))
        }
        None => (authority, None),
    };
    let host = host_part.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 {
        return Err("invalid host name length".into());
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(format!("invalid host label `{label}`"));
        }
    }
    if wildcard {
        // A wildcard must land on a registrable domain: one label (`*.com`)
        // and the built-in public-suffix table (`*.co.uk`) are rejected.
        if !host.contains('.') || PUBLIC_SUFFIXES.contains(&host.as_str()) {
            return Err(format!(
                "`*.{host}` does not cover a registrable domain (public suffix)"
            ));
        }
    }
    Ok(HostPattern {
        wildcard,
        host,
        port,
    })
}

fn parse_matched_authority(authority: &str) -> Option<(String, u16)> {
    let authority = authority.trim();
    if authority.is_empty() {
        return None;
    }
    let (host_part, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') {
                return None;
            }
            let parsed: u16 = port.parse().ok()?;
            if parsed == 0 {
                return None;
            }
            (host, parsed)
        }
        None => (authority, 443),
    };
    let host = host_part.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.contains('*') || host.contains('/') || host.contains('\\') {
        return None;
    }
    if host.split('.').any(|label| {
        label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }) {
        return None;
    }
    Some((host, port))
}

impl HostPattern {
    fn matches(&self, host: &str, port: u16) -> bool {
        let host_matches = if self.wildcard {
            // Lazer: `*.example.com` also covers the apex `example.com`.
            host == self.host
                || (host.len() > self.host.len()
                    && host.ends_with(&self.host)
                    && host.as_bytes()[host.len() - self.host.len() - 1] == b'.')
        } else {
            host == self.host
        };
        host_matches && port == self.port.unwrap_or(443)
    }
}

/// Which declared host allow-list a lookup uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessKind {
    /// JSON/API hosts declared in `permissions.network`.
    Network,
    /// Audio and artwork hosts declared in `permissions.media`.
    Media,
}

impl Permissions {
    /// True when `authority` is covered by this allow-list.
    ///
    /// `authority` may be `host` or `host:port`; a missing port means 443.
    /// Entries without a port also mean 443, so `api.example.com:8443` only
    /// matches an entry that explicitly declares 8443. Hosts compare
    /// case-insensitively. `*.example.com` covers the apex and every
    /// subdomain at a label boundary, but never a look-alike suffix.
    pub fn allows_host(&self, authority: &str, kind: AccessKind) -> bool {
        let Some((host, port)) = parse_matched_authority(authority) else {
            return false;
        };
        let list = match kind {
            AccessKind::Network => &self.network,
            AccessKind::Media => &self.media,
        };
        list.iter()
            .filter_map(|pattern| parse_host_pattern(pattern).ok())
            .any(|pattern| pattern.matches(&host, port))
    }
}

/// Validate a manifest against schema 1 (the local subset).
///
/// This checks the identifier/name/version, API version, kind and provider,
/// safe entry path, auth spellings, and host permission syntax including
/// public-suffix protection for wildcards. Capabilities are not rejected for
/// unknown names (Lazer ignores them); use [`Manifest::normalized_capabilities`]
/// for comparisons.
pub fn validate_manifest(manifest: &Manifest) -> Result<(), PluginError> {
    if manifest.api_version != 1 {
        return Err(PluginError::ApiVersion(manifest.api_version));
    }
    if !valid_id(&manifest.id) {
        return Err(PluginError::Manifest(format!(
            "invalid plugin id `{}`: expected ^[a-z][a-z0-9_.-]{{2,79}}$",
            manifest.id
        )));
    }
    let name_len = manifest.name.chars().count();
    if manifest.name.trim().is_empty() || name_len > 100 {
        return Err(PluginError::Manifest(
            "name must be non-empty and at most 100 characters".into(),
        ));
    }
    if !valid_version(&manifest.version) {
        return Err(PluginError::Manifest(format!(
            "version `{}` is not a basic semantic version (expected MAJOR.MINOR.PATCH with optional -pre/+build)",
            manifest.version
        )));
    }
    match manifest.kind {
        PluginKind::Gateway => {
            if manifest.provider.is_none() {
                return Err(PluginError::Manifest(
                    "gateway plugins must declare `provider`".into(),
                ));
            }
        }
        PluginKind::Theme | PluginKind::Other => {}
    }
    if let Some(provider) = &manifest.provider
        && !valid_provider(provider)
    {
        return Err(PluginError::Manifest(format!(
            "invalid provider `{provider}`: expected ^[a-z][a-z0-9_-]{{1,39}}$ and not `local`"
        )));
    }
    if !is_safe_relative_path(&manifest.entry) {
        return Err(PluginError::Entry(format!(
            "entry `{}` must be a safe relative path without `.`/`..`, drive or backslash",
            manifest.entry
        )));
    }
    if !manifest.entry.to_ascii_lowercase().ends_with(".lua") {
        return Err(PluginError::Entry(format!(
            "entry `{}` must end in .lua",
            manifest.entry
        )));
    }
    for mode in &manifest.auth {
        if !matches!(
            mode.as_str(),
            "qr" | "sms" | "password" | "cookie" | "exportCookie"
        ) {
            return Err(PluginError::Manifest(format!(
                "unsupported auth mode `{mode}` (allowed: qr, sms, password, cookie, exportCookie)"
            )));
        }
    }
    if manifest.permissions.network.len() > 32 {
        return Err(PluginError::Manifest(
            "permissions.network must contain at most 32 entries".into(),
        ));
    }
    for pattern in manifest
        .permissions
        .network
        .iter()
        .chain(manifest.permissions.media.iter())
    {
        if let Err(reason) = parse_host_pattern(pattern) {
            return Err(PluginError::Manifest(format!(
                "invalid host permission `{pattern}`: {reason}"
            )));
        }
    }
    Ok(())
}

/// True only for globally-routable unicast addresses.
///
/// The HTTP transport calls this during its DNS preflight; proxy fake-IP
/// ranges are handled separately in `http`.
pub fn is_public_ip(addr: std::net::IpAddr) -> bool {
    match addr {
        std::net::IpAddr::V4(v4) => is_public_v4(v4),
        std::net::IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: std::net::Ipv4Addr) -> bool {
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

fn is_public_v6(ip: std::net::Ipv6Addr) -> bool {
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
            description: String::new(),
            author: String::new(),
            kind: PluginKind::Gateway,
            provider: Some("example".into()),
            capabilities: vec!["search".into()],
            auth: vec!["cookie".into()],
            permissions: Permissions::default(),
        }
    }

    #[test]
    fn manifest_defaults_and_camel_case() {
        let parsed: Manifest = serde_json::from_value(serde_json::json!({
            "id": "org.example.defaults",
            "name": "Defaults",
            "version": "1.0.0",
            "apiVersion": 1
        }))
        .unwrap();
        assert_eq!(parsed.entry, "main.lua");
        assert_eq!(parsed.kind, PluginKind::Gateway);
        assert_eq!(parsed.provider, None);
        assert!(parsed.description.is_empty());
        assert!(parsed.permissions.network.is_empty());
        assert!(!parsed.permissions.storage);
        // A gateway without a provider is valid serde but not valid schema.
        assert!(matches!(
            validate_manifest(&parsed),
            Err(PluginError::Manifest(_))
        ));

        let missing_api: Result<Manifest, _> = serde_json::from_value(serde_json::json!({
            "id": "org.example.defaults",
            "name": "Defaults",
            "version": "1.0.0",
            "provider": "example"
        }));
        assert!(missing_api.is_err(), "apiVersion must be explicit");
    }

    #[test]
    fn manifest_serializes_kind_as_type() {
        let value = serde_json::to_value(manifest()).unwrap();
        assert_eq!(value["type"], "gateway");
        assert_eq!(value["apiVersion"], 1);
        assert!(value.get("kind").is_none());
    }

    #[test]
    fn manifest_accepts_old_permission_fields_and_new_defaults() {
        let parsed: Permissions = serde_json::from_value(
            serde_json::json!({"network": [], "media": [], "storage": false}),
        )
        .unwrap();
        assert_eq!(parsed, Permissions::default());
        assert!(parsed.data.is_empty());
        assert!(!parsed.filesystem);
        let all: Permissions = serde_json::from_value(serde_json::json!({
            "network": ["api.example.com"], "media": ["*.cdn.example.com:8443"],
            "storage": true, "filesystem": true, "data": ["library"]
        }))
        .unwrap();
        assert_eq!(all.data, vec!["library"]);
    }

    #[test]
    fn manifest_rejects_bad_identity_name_version_and_api() {
        for id in [
            "ab",
            "Upper.case",
            "../evil",
            "a".repeat(81).as_str(),
            "1st.bad",
        ] {
            let mut bad = manifest();
            bad.id = id.into();
            assert!(validate_manifest(&bad).is_err(), "id {id}");
        }
        for name in ["", "   ", &"x".repeat(101)] {
            let mut bad = manifest();
            bad.name = name.into();
            assert!(validate_manifest(&bad).is_err());
        }
        for version in [
            "",
            "1",
            "1.2",
            "01.2.3",
            "1.2.3-",
            "1.2.3+",
            "v1.2.3",
            "1.2.3-a..b",
        ] {
            let mut bad = manifest();
            bad.version = version.into();
            assert!(validate_manifest(&bad).is_err(), "version {version}");
        }
        for version in [
            "1.2.3",
            "2.0.0-beta.1",
            "1.2.3+build.5",
            "1.2.3-rc.1+sha.abc",
        ] {
            let mut good = manifest();
            good.version = version.into();
            assert!(validate_manifest(&good).is_ok(), "version {version}");
        }
        let mut wrong = manifest();
        wrong.api_version = 2;
        assert_eq!(validate_manifest(&wrong), Err(PluginError::ApiVersion(2)));
    }

    #[test]
    fn manifest_kind_and_provider_rules() {
        let mut theme = manifest();
        theme.kind = PluginKind::Theme;
        theme.provider = None;
        assert!(validate_manifest(&theme).is_ok());

        let mut other = manifest();
        other.kind = PluginKind::Other;
        other.provider = Some("bad Provider".into());
        assert!(validate_manifest(&other).is_err());

        let mut gateway = manifest();
        gateway.provider = None;
        assert!(validate_manifest(&gateway).is_err());
        for provider in ["local", "a", "Upper", "has space", &"a".repeat(41)] {
            let mut bad = manifest();
            bad.provider = Some(provider.into());
            assert!(validate_manifest(&bad).is_err(), "provider {provider}");
        }
        let mut good = manifest();
        good.provider = Some("sulafat_example".into());
        assert!(validate_manifest(&good).is_ok());

        let unknown: Result<PluginKind, _> = serde_json::from_value(serde_json::json!("bogus"));
        assert!(unknown.is_err());
    }

    #[test]
    fn manifest_entry_must_be_safe_and_lua() {
        for entry in [
            "../outside.lua",
            "/abs.lua",
            "C:\\evil.lua",
            "dir\\evil.lua",
            "a/./b.lua",
            "a/../b.lua",
            "a//b.lua",
            "main.txt",
            "main.lua/",
            "bad<name>.lua",
            "main.lua ",
        ] {
            let mut bad = manifest();
            bad.entry = entry.into();
            assert!(validate_manifest(&bad).is_err(), "entry {entry}");
        }
        let mut good = manifest();
        good.entry = "src/entry.lua".into();
        assert!(validate_manifest(&good).is_ok());
    }

    #[test]
    fn manifest_auth_and_network_rules() {
        let mut auth = manifest();
        auth.auth = vec![
            "qr".into(),
            "sms".into(),
            "password".into(),
            "cookie".into(),
            "exportCookie".into(),
        ];
        assert!(validate_manifest(&auth).is_ok());
        auth.auth = vec!["token".into()];
        assert!(validate_manifest(&auth).is_err());

        let mut perms = manifest();
        perms.permissions.network = (0..33).map(|i| format!("host{i}.example.com")).collect();
        assert!(validate_manifest(&perms).is_err());
        perms.permissions.network = vec![
            "api.example.com".into(),
            "*.example.com".into(),
            "api.example.com:8443".into(),
            "*.cdn.example.com:8443".into(),
        ];
        assert!(validate_manifest(&perms).is_ok());

        for pattern in [
            "https://api.example.com",
            "api.example.com/path",
            "api.example.com:99999",
            "api.example.com:0",
            "*.*.example.com",
            "*.",
            "*.com",
            "*.org",
            "*.net",
            "*.co.uk",
            "*.com.cn",
            "*.co.jp",
            "*.co.kr",
            "*.com.au",
            "*.gov.uk",
            "*.org.uk",
            "*.workers.dev",
            "*.pages.dev",
            "*.github.io",
            "foo..bar",
            "-bad.example.com",
            "api.example.com:",
        ] {
            let mut bad = manifest();
            bad.permissions.network = vec![pattern.into()];
            assert!(validate_manifest(&bad).is_err(), "pattern {pattern}");
        }
    }

    #[test]
    fn capabilities_are_normalized_case_and_separator_insensitively() {
        let mut m = manifest();
        m.capabilities = vec![
            "listenTogether".into(),
            "LISTEN-together".into(),
            "player_events".into(),
            "lyrics".into(),
        ];
        assert!(m.has_capability("listen_together"));
        assert!(m.has_capability("PLAYER-EVENTS"));
        assert_eq!(
            m.normalized_capabilities(),
            vec!["listentogether", "playerevents", "lyrics"]
        );
    }

    #[test]
    fn host_allow_list_matches_exact_wildcard_apex_ports_and_labels() {
        let p = Permissions {
            network: vec![
                "api.example.com".into(),
                "*.cdn.example.org".into(),
                "secure.example.net:8443".into(),
            ],
            media: vec!["media.example.com".into()],
            ..Permissions::default()
        };
        assert!(p.allows_host("api.example.com", AccessKind::Network));
        assert!(p.allows_host("API.Example.COM", AccessKind::Network));
        assert!(p.allows_host("api.example.com:443", AccessKind::Network));
        assert!(!p.allows_host("api.example.com:8443", AccessKind::Network));
        assert!(!p.allows_host("evil.com", AccessKind::Network));
        assert!(
            p.allows_host("cdn.example.org", AccessKind::Network),
            "apex"
        );
        assert!(p.allows_host("a.cdn.example.org", AccessKind::Network));
        assert!(p.allows_host("deep.a.cdn.example.org", AccessKind::Network));
        assert!(!p.allows_host("xcdn.example.org", AccessKind::Network));
        assert!(p.allows_host("secure.example.net:8443", AccessKind::Network));
        assert!(!p.allows_host("secure.example.net", AccessKind::Network));
        assert!(!p.allows_host("secure.example.net:443", AccessKind::Network));
        assert!(p.allows_host("media.example.com", AccessKind::Media));
        assert!(!p.allows_host("api.example.com", AccessKind::Media));
        assert!(!p.allows_host("", AccessKind::Network));
        assert!(!p.allows_host("api.example.com/path", AccessKind::Network));
    }

    #[test]
    fn public_ip_guard_blocks_local_and_reserved_ranges() {
        for s in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "2606:2800:220:1:248:1893:25c8:1946",
        ] {
            assert!(is_public_ip(s.parse().unwrap()), "{s} should be allowed");
        }
        for s in [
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
        ] {
            assert!(!is_public_ip(s.parse().unwrap()), "{s} should be blocked");
        }
    }

    #[test]
    fn registrable_domain_and_credential_scope_use_public_suffixes() {
        assert_eq!(
            registrable_domain("music.163.com").as_deref(),
            Some("163.com")
        );
        assert_eq!(registrable_domain("a.b.co.uk").as_deref(), Some("b.co.uk"));
        assert_eq!(
            registrable_domain("evil.workers.dev").as_deref(),
            Some("evil.workers.dev")
        );
        assert_eq!(registrable_domain("co.uk"), None);
        assert_eq!(registrable_domain("localhost"), None);
        assert_eq!(registrable_domain("127.0.0.1"), None);
        let permissions = Permissions {
            network: vec![
                "*.music.126.net".into(),
                "music.163.com".into(),
                "interface.music.163.com".into(),
            ],
            ..Permissions::default()
        };
        assert_eq!(
            primary_credential_domain(&permissions).as_deref(),
            Some("163.com")
        );
        let wildcard_only = Permissions {
            network: vec!["*.example.org".into()],
            ..Permissions::default()
        };
        assert_eq!(
            primary_credential_domain(&wildcard_only).as_deref(),
            Some("example.org")
        );
    }
}
