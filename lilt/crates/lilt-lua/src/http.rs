//! Permission-checked HTTPS transport for `host.http`.
//!
//! The policy layer is platform independent: only `https://` URLs are
//! accepted, the host/port must match the manifest's `permissions.network`
//! allow-list, and DNS preflight rejects targets that resolve to non-public
//! addresses. The Windows implementation uses WinHTTP for TLS and system
//! proxy support; Android goes through the platform `HttpURLConnection` over
//! JNI; automatic redirects are disabled. Other platforms report the
//! transport as unavailable.

use crate::manifest::{
    AccessKind, CROSS_ORIGIN_STRIP_HEADERS, Permissions, is_public_ip, primary_credential_domain,
    registrable_domain,
};
use std::collections::BTreeMap;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{OnceLock, RwLock};

pub(crate) const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;
pub(crate) const MAX_RESPONSE_BODY: usize = 8 * 1024 * 1024;
pub(crate) const MAX_HEADER_BYTES: usize = 64 * 1024;
pub(crate) const MAX_HEADER_COUNT: usize = 128;
const MAX_URL_BYTES: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HttpsTarget {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) path: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HttpRequest {
    pub(crate) url: String,
    pub(crate) method: String,
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) body: Vec<u8>,
}

/// Receives the status line and body chunks while the transport is reading a
/// response, so callers can stream large media instead of buffering it all.
pub(crate) trait ResponseSink {
    fn on_response(
        &mut self,
        status: u16,
        headers: &BTreeMap<String, String>,
    ) -> Result<(), String>;
    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), String>;
}

struct CollectBody {
    body: Vec<u8>,
}

impl ResponseSink for CollectBody {
    fn on_response(
        &mut self,
        _status: u16,
        _headers: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        Ok(())
    }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), String> {
        self.body.extend_from_slice(chunk);
        Ok(())
    }
}

/// Parse an HTTPS URL, rejecting credentials, fragments, non-HTTPS schemes
/// and syntactically unsafe authorities.
pub(crate) fn parse_https_target(url: &str) -> Result<HttpsTarget, String> {
    if url.len() > MAX_URL_BYTES {
        return Err("URL is too long".into());
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("only https URLs are allowed".into());
    };
    let rest = rest.split('#').next().unwrap_or(rest);
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let remainder = &rest[authority_end..];
    if authority.is_empty() {
        return Err("URL is missing a host".into());
    }
    if authority.contains('@') {
        return Err("URL must not contain a username or password".into());
    }
    if authority
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("URL authority contains whitespace or control characters".into());
    }
    let (host_part, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') || host.starts_with('[') {
                return Err("IPv6 literals are not supported in host.http URLs".into());
            }
            let port: u16 = port
                .parse()
                .map_err(|_| "URL port is not a valid number".to_string())?;
            if port == 0 {
                return Err("URL port must be between 1 and 65535".into());
            }
            (host, port)
        }
        None => (authority, 443),
    };
    let host = host_part.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || host.contains('*')
        || host.contains('\\')
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
    {
        return Err("URL host is invalid".into());
    }
    let path = if remainder.is_empty() {
        "/".to_string()
    } else if remainder.starts_with('?') {
        format!("/{remainder}")
    } else {
        remainder.to_string()
    };
    if path
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err("URL path contains whitespace, control characters or backslash".into());
    }
    Ok(HttpsTarget { host, port, path })
}

/// Enforce manifest network permission and the non-public-IP guard.
pub(crate) fn authorize_target(
    permissions: &Permissions,
    target: &HttpsTarget,
) -> Result<(), String> {
    if permissions.network.is_empty() {
        return Err("Network permission required".into());
    }
    let authority = format!("{}:{}", target.host, target.port);
    if !permissions.allows_host(&authority, AccessKind::Network) {
        return Err("Network permission denied".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FakeIpMode {
    /// Default: only globally routable public unicast addresses are allowed.
    Deny,
    /// Allow explicitly configured CIDRs (in addition to public addresses).
    Configured,
    /// Allow every address that is not hard-blocked private/local space.
    AllowAll,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FakeIpPolicy {
    mode: FakeIpMode,
    ranges: Vec<(u32, u8)>,
}

impl Default for FakeIpPolicy {
    fn default() -> Self {
        Self {
            mode: FakeIpMode::Deny,
            ranges: Vec::new(),
        }
    }
}

fn parse_ipv4_cidr(text: &str) -> Option<(u32, u8)> {
    let (address, prefix) = text.trim().split_once('/')?;
    let ip: std::net::Ipv4Addr = address.trim().parse().ok()?;
    let prefix: u8 = prefix.trim().parse().ok()?;
    if prefix > 32 {
        return None;
    }
    Some((u32::from(ip), prefix))
}

fn parse_fake_ip_policy_from_env() -> FakeIpPolicy {
    let mode = std::env::var("LILT_FAKE_IP_POLICY")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match mode.as_str() {
        "allow_all" | "allow-all" => FakeIpPolicy {
            mode: FakeIpMode::AllowAll,
            ranges: Vec::new(),
        },
        "configured" | "cidr" => {
            let ranges: Vec<(u32, u8)> = std::env::var("LILT_FAKE_IP_RANGES")
                .unwrap_or_default()
                .split(',')
                .filter_map(parse_ipv4_cidr)
                .collect();
            FakeIpPolicy {
                mode: FakeIpMode::Configured,
                ranges: if ranges.is_empty() {
                    vec![(0xC612_0000, 15)]
                } else {
                    ranges
                },
            }
        }
        _ => FakeIpPolicy::default(),
    }
}

static FAKE_IP_POLICY: OnceLock<RwLock<FakeIpPolicy>> = OnceLock::new();

fn fake_ip_policy_cell() -> &'static RwLock<FakeIpPolicy> {
    FAKE_IP_POLICY.get_or_init(|| RwLock::new(parse_fake_ip_policy_from_env()))
}

fn current_fake_ip_policy() -> FakeIpPolicy {
    fake_ip_policy_cell()
        .read()
        .map(|policy| policy.clone())
        .unwrap_or_else(|error| error.into_inner().clone())
}

/// Explicit application opt-in for the common 198.18.0.0/15 fake-IP pool.
/// Used when the user enables the fake-IP option in Settings → Storage.
/// An explicit `LILT_FAKE_IP_POLICY` environment value always wins.
pub fn set_fake_ip_allow_198_18(allowed: bool) {
    if std::env::var("LILT_FAKE_IP_POLICY")
        .ok()
        .is_some_and(|value| !value.trim().is_empty())
    {
        return;
    }
    let policy = FakeIpPolicy {
        mode: if allowed {
            FakeIpMode::Configured
        } else {
            FakeIpMode::Deny
        },
        ranges: if allowed {
            vec![(0xC612_0000, 15)]
        } else {
            Vec::new()
        },
    };
    if let Ok(mut guard) = fake_ip_policy_cell().write() {
        *guard = policy;
    }
}

/// Proxy clients with fake-IP DNS (Clash/Mihomo, sing-box, Surge; system
/// proxy or transparent/TUN/TProxy gateway) hand out addresses such as
/// 198.18.0.0/15 for allow-listed hosts. These are rejected by default and
/// only accepted through an explicit policy (the Storage fake-IP switch or
/// `LILT_FAKE_IP_POLICY=configured|allow_all` with optional
/// `LILT_FAKE_IP_RANGES=198.18.0.0/15,...`).
#[cfg(test)]
fn is_fake_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let n = u32::from(v4);
            n & 0xFFFE_0000 == 0xC612_0000
        }
        std::net::IpAddr::V6(_) => false,
    }
}

fn is_hard_blocked(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            if v4.is_unspecified()
                || v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
            {
                return true;
            }
            let n = u32::from(v4);
            const HARD_BLOCKED: &[(u32, u32)] = &[
                (0x0000_0000, 8),
                (0x6440_0000, 10),
                (0xC000_0000, 24),
                (0xF000_0000, 4),
            ];
            HARD_BLOCKED.iter().any(|&(base, prefix)| {
                let mask = u32::MAX << (32 - prefix);
                n & mask == base & mask
            })
        }
        std::net::IpAddr::V6(v6) => {
            if v6.is_unspecified() || v6.is_loopback() || v6.is_multicast() {
                return true;
            }
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_hard_blocked(std::net::IpAddr::V4(v4));
            }
            let seg = v6.segments();
            if seg[0] == 0x2001 && seg[1] == 0x0000 {
                return true;
            }
            if (seg[0] & 0xfe00) == 0xfc00 || (seg[0] & 0xffc0) == 0xfe80 {
                return true;
            }
            seg[0] == 0x2001 && seg[1] == 0x0db8
        }
    }
}

fn ip_allowed_by_policy(ip: std::net::IpAddr, policy: &FakeIpPolicy) -> bool {
    if is_public_ip(ip) {
        return true;
    }
    if is_hard_blocked(ip) {
        return false;
    }
    match policy.mode {
        FakeIpMode::Deny => false,
        FakeIpMode::AllowAll => true,
        FakeIpMode::Configured => match ip {
            std::net::IpAddr::V4(v4) => {
                let n = u32::from(v4);
                policy.ranges.iter().any(|&(network, prefix)| {
                    let mask = if prefix == 0 {
                        0
                    } else {
                        u32::MAX << (32 - prefix as u32)
                    };
                    n & mask == network & mask
                })
            }
            std::net::IpAddr::V6(_) => false,
        },
    }
}

fn validate_resolved_addresses(
    addresses: &[SocketAddr],
    policy: &FakeIpPolicy,
) -> Result<(), String> {
    if addresses.is_empty() {
        return Err("DNS resolution returned no addresses".into());
    }
    for address in addresses {
        if !ip_allowed_by_policy(address.ip(), policy) {
            return Err(
                "Network permission denied: target resolves to a non-public address".into(),
            );
        }
    }
    Ok(())
}

/// Resolve the target once and validate every returned address. The resolved
/// addresses are returned so a direct transport can connect to an
/// already-checked address instead of resolving a second time (DNS rebinding
/// / TOCTOU).
pub(crate) fn resolve_target_addresses(target: &HttpsTarget) -> Result<Vec<SocketAddr>, String> {
    let addresses: Vec<SocketAddr> = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map_err(|error| format!("DNS resolution for {} failed: {error}", target.host))?
        .collect();
    validate_resolved_addresses(&addresses, &current_fake_ip_policy())?;
    Ok(addresses)
}

#[cfg(windows)]
fn wide_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // SAFETY: Win32 returns NUL-terminated UTF-16 buffers for these APIs.
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

/// Static system proxy or PAC URL configured for the current user. WPAD
/// auto-detect alone is ignored here: without an explicit proxy the direct
/// pinned transport is used, which never loses IP validation.
#[cfg(windows)]
fn windows_system_proxy_configured() -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WinHttpGetIEProxyConfigForCurrentUser,
    };
    // SAFETY: plain C struct of integers and nullable pointers.
    let mut config: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = unsafe { std::mem::zeroed() };
    // SAFETY: config is writable and live for the duration of the call.
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut config) } == 0 {
        return false;
    }
    let proxy = wide_string(config.lpszProxy);
    let auto_config = wide_string(config.lpszAutoConfigUrl);
    // SAFETY: these pointers were allocated by WinHTTP and are freed once.
    unsafe {
        if !config.lpszProxy.is_null() {
            GlobalFree(config.lpszProxy as _);
        }
        if !config.lpszProxyBypass.is_null() {
            GlobalFree(config.lpszProxyBypass as _);
        }
        if !config.lpszAutoConfigUrl.is_null() {
            GlobalFree(config.lpszAutoConfigUrl as _);
        }
    }
    !proxy.trim().is_empty() || !auto_config.trim().is_empty()
}

fn header_name_dropped(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "content-length"
            | "connection"
            | "transfer-encoding"
            | "upgrade"
            | "expect"
            | "proxy-connection"
            | "proxy-authorization"
            | "keep-alive"
            | "te"
            | "trailer"
    )
}

fn header_name_valid(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn prepare_headers(headers: &BTreeMap<String, String>) -> Result<String, String> {
    if headers.len() > MAX_HEADER_COUNT {
        return Err("too many request headers".into());
    }
    let mut bytes = 0usize;
    let mut lines = Vec::new();
    for (name, value) in headers {
        if header_name_dropped(name) {
            // Lazer drops hop-by-hop and framing headers rather than letting a
            // plugin override them or inject extra header lines.
            continue;
        }
        if !header_name_valid(name) {
            return Err(format!("request header name `{name}` is invalid"));
        }
        if value.contains(['\r', '\n', '\0']) || value.chars().any(|c| c.is_control() && c != '\t')
        {
            return Err(format!(
                "request header `{name}` contains a control character"
            ));
        }
        bytes = bytes
            .saturating_add(name.len())
            .saturating_add(value.len())
            .saturating_add(4);
        if bytes > MAX_HEADER_BYTES {
            return Err("request headers exceed 64 KiB".into());
        }
        lines.push(format!("{name}: {value}"));
    }
    Ok(lines.join("\r\n"))
}

#[cfg(any(windows, target_os = "linux", target_os = "android", test))]
fn parse_response_headers(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let mut bytes = 0usize;
    let mut count = 0usize;
    for line in raw.split("\r\n").skip(1) {
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        if name.is_empty() {
            continue;
        }
        count += 1;
        bytes = bytes
            .saturating_add(name.len())
            .saturating_add(value.len())
            .saturating_add(4);
        if count > MAX_HEADER_COUNT || bytes > MAX_HEADER_BYTES {
            return Err("response headers exceed the 64 KiB / 128-entry limit".into());
        }
        headers
            .entry(name)
            .and_modify(|existing| {
                existing.push('\n');
                existing.push_str(value);
            })
            .or_insert_with(|| value.to_string());
    }
    Ok(headers)
}

/// Send one permission-checked request.
pub(crate) fn request(
    permissions: &Permissions,
    request: HttpRequest,
) -> Result<HttpResponse, String> {
    request_limited(permissions, request, MAX_RESPONSE_BODY)
}

/// One-shot HTTPS GET for the application itself (currently the About-page
/// update check and the Lua plugin store). It runs through the same policy
/// layer as `host.http` (HTTPS-only, allow-list, header filtering, public-IP
/// DNS preflight with fake-IP proxy handling, body cap, no redirects).
pub fn app_https_get(
    url: &str,
    network_allow: &[String],
    headers: BTreeMap<String, String>,
    max_response_body: usize,
) -> Result<(u16, Vec<u8>), String> {
    let permissions = Permissions {
        network: network_allow.to_vec(),
        ..Permissions::default()
    };
    let request = HttpRequest {
        url: url.to_string(),
        method: "GET".into(),
        headers,
        body: Vec::new(),
    };
    let response = request_with_policy(&permissions, request, max_response_body, true)?;
    Ok((response.status, response.body))
}

/// Download an application-owned HTTPS URL through the same policy layer,
/// forwarding body chunks to `sink` and following up to five redirects. Every
/// hop must stay inside `network_allow`; this is used for GitHub release
/// assets, whose download URL redirects to a release-assets host.
pub fn app_https_download(
    url: &str,
    network_allow: &[String],
    headers: BTreeMap<String, String>,
    max_response_body: usize,
    sink: &mut dyn FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, String> {
    let permissions = Permissions {
        network: network_allow.to_vec(),
        ..Permissions::default()
    };
    let mut current = url.to_string();
    for _hop in 0..6 {
        let request = HttpRequest {
            url: current.clone(),
            method: "GET".into(),
            headers: headers.clone(),
            body: Vec::new(),
        };
        let mut location: Option<String> = None;
        let mut redirect = false;
        let mut written = 0u64;
        let result = {
            let mut download = DownloadSink {
                sink: &mut *sink,
                location: &mut location,
                redirect: &mut redirect,
                written: &mut written,
            };
            request_stream_limited(&permissions, request, max_response_body, &mut download)
        };
        match result {
            Ok(_) => return Ok(written),
            Err(error) => {
                if !redirect {
                    return Err(error);
                }
                let Some(next) = location
                    .as_deref()
                    .and_then(|location| resolve_redirect_url(&current, location))
                else {
                    return Err("下载重定向缺少有效地址".into());
                };
                current = next;
            }
        }
    }
    Err("下载重定向次数过多".into())
}

struct DownloadSink<'a> {
    sink: &'a mut dyn FnMut(&[u8]) -> Result<(), String>,
    location: &'a mut Option<String>,
    redirect: &'a mut bool,
    written: &'a mut u64,
}

impl ResponseSink for DownloadSink<'_> {
    fn on_response(
        &mut self,
        status: u16,
        headers: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if (300..400).contains(&status) {
            *self.location = headers.get("location").cloned();
            *self.redirect = true;
            return Err("redirect".into());
        }
        if !(200..300).contains(&status) {
            return Err(format!("下载请求返回 HTTP {status}"));
        }
        Ok(())
    }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), String> {
        (self.sink)(chunk)?;
        *self.written += chunk.len() as u64;
        Ok(())
    }
}

fn resolve_redirect_url(current: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.is_empty() {
        return None;
    }
    if location.starts_with("https://") {
        return Some(location.to_string());
    }
    if location.starts_with("http://") || location.starts_with("//") {
        return None;
    }
    let rest = current.strip_prefix("https://")?;
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if location.starts_with('/') {
        return Some(format!("https://{authority}{location}"));
    }
    let after_authority = &rest[authority_end..];
    let path_part = after_authority.split('?').next().unwrap_or(after_authority);
    let parent = match path_part.rfind('/') {
        Some(index) => &path_part[..=index],
        None => "/",
    };
    Some(format!("https://{authority}{parent}{location}"))
}

/// Send one permission-checked request with a caller-supplied response cap.
/// Used by the backend's media cache path; Lua can only use the 8 MiB limit
/// through `host.http`.
pub(crate) fn request_limited(
    permissions: &Permissions,
    request: HttpRequest,
    max_response_body: usize,
) -> Result<HttpResponse, String> {
    request_with_policy(permissions, request, max_response_body, true)
}

/// Send one permission-checked request and forward the body to `sink` as it
/// arrives instead of collecting it in memory.
pub(crate) fn request_stream_limited(
    permissions: &Permissions,
    request: HttpRequest,
    max_response_body: usize,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    request_sink_with_policy(permissions, request, max_response_body, true, sink)
}

fn request_with_policy(
    permissions: &Permissions,
    request: HttpRequest,
    max_response_body: usize,
    check_public_dns: bool,
) -> Result<HttpResponse, String> {
    let mut sink = CollectBody { body: Vec::new() };
    let (status, headers) = request_sink_with_policy(
        permissions,
        request,
        max_response_body,
        check_public_dns,
        &mut sink,
    )?;
    Ok(HttpResponse {
        status,
        headers,
        body: sink.body,
    })
}

/// Strip credential headers when the request leaves the plugin's primary
/// credential domain (the first explicit network allow-list host). This keeps
/// cookies/tokens from leaking to unrelated allow-listed hosts (for example a
/// CDN or image host) and enables the cross-origin strip list on redirects.
fn strip_cross_origin_credentials(
    headers: &mut BTreeMap<String, String>,
    target: &HttpsTarget,
    permissions: &Permissions,
) {
    if headers.is_empty() {
        return;
    }
    let allowed = match (
        primary_credential_domain(permissions),
        registrable_domain(&target.host),
    ) {
        (Some(expected), Some(actual)) => expected == actual,
        _ => false,
    };
    if allowed {
        return;
    }
    headers.retain(|name, _| {
        !CROSS_ORIGIN_STRIP_HEADERS
            .iter()
            .any(|stripped| name.eq_ignore_ascii_case(stripped))
    });
}

fn request_sink_with_policy(
    permissions: &Permissions,
    request: HttpRequest,
    max_response_body: usize,
    check_public_dns: bool,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    let target = parse_https_target(&request.url)?;
    authorize_target(permissions, &target)?;
    let method = request.method.to_ascii_uppercase();
    if !matches!(
        method.as_str(),
        "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "HEAD"
    ) {
        return Err(format!("unsupported HTTP method `{method}`"));
    }
    if request.body.len() > MAX_REQUEST_BODY {
        return Err("request body exceeds 2 MiB".into());
    }
    let mut headers = request.headers;
    strip_cross_origin_credentials(&mut headers, &target, permissions);
    let header_text = prepare_headers(&headers)?;
    let resolved = if check_public_dns {
        Some(resolve_target_addresses(&target)?)
    } else {
        None
    };
    send(
        &target,
        &method,
        &header_text,
        &request.body,
        max_response_body,
        resolved.as_deref(),
        sink,
    )
}

#[cfg(windows)]
fn send(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    if windows_system_proxy_configured() {
        send_winhttp(
            target,
            method,
            header_text,
            body,
            max_response_body,
            resolved,
            sink,
        )
    } else {
        send_rustls(
            target,
            method,
            header_text,
            body,
            max_response_body,
            resolved,
            sink,
        )
    }
}

#[cfg(windows)]
fn send_winhttp(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    // Proxy transport: WinHTTP connects to the user's configured system
    // proxy, so the local DNS answer is validated but not used as a socket
    // destination. The proxy side resolves the allow-listed hostname.
    let _ = resolved;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, GetLastError};
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_RAW_HEADERS_CRLF, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetOption, WinHttpSetTimeouts,
    };

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: this handle was returned by WinHttpOpen/Connect/OpenRequest
                // and is closed exactly once by its owner.
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error(stage: &str) -> String {
        // SAFETY: GetLastError has no preconditions.
        let code = unsafe { GetLastError() };
        format!("HTTP transport failed at {stage}: WinHTTP error {code}")
    }

    let agent = wide("Sulafat/0.3");
    // SAFETY: valid null-terminated strings and documented WinHTTP arguments.
    let session = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        )
    };
    if session.is_null() {
        return Err(last_error("open"));
    }
    let session = Handle(session);
    // SAFETY: session is a live WinHTTP handle.
    if unsafe { WinHttpSetTimeouts(session.0, 5_000, 10_000, 15_000, 30_000) } == 0 {
        return Err(last_error("timeouts"));
    }
    let host = wide(&target.host);
    // SAFETY: session is live; host is a valid NUL-terminated UTF-16 string.
    let connection = unsafe { WinHttpConnect(session.0, host.as_ptr(), target.port, 0) };
    if connection.is_null() {
        return Err(last_error("connect"));
    }
    let connection = Handle(connection);
    let method = wide(method);
    let path = wide(&target.path);
    // SAFETY: connection is live; method/path are valid NUL-terminated UTF-16 strings.
    let request = unsafe {
        WinHttpOpenRequest(
            connection.0,
            method.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return Err(last_error("open request"));
    }
    let request = Handle(request);
    let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    // SAFETY: request is live and redirect_policy is a valid DWORD option buffer.
    if unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&redirect_policy as *const u32).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
    } == 0
    {
        return Err(last_error("disable redirects"));
    }

    let headers = wide(header_text);
    let header_length = header_text.encode_utf16().count() as u32;
    let body_length =
        u32::try_from(body.len()).map_err(|_| "request body is too large".to_string())?;
    let body_pointer = if body.is_empty() {
        null()
    } else {
        body.as_ptr().cast::<c_void>()
    };
    // SAFETY: all buffers are valid for their declared lengths; the request
    // handle is live. WinHTTP adds Host and Content-Length itself.
    if unsafe {
        WinHttpSendRequest(
            request.0,
            if header_text.is_empty() {
                null()
            } else {
                headers.as_ptr()
            },
            header_length,
            body_pointer,
            body_length,
            body_length,
            0,
        )
    } == 0
    {
        return Err(last_error("send"));
    }
    // SAFETY: request is a live request handle and the final parameter is reserved.
    if unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0 {
        return Err(last_error("receive"));
    }

    let mut status: u32 = 0;
    let mut status_length = size_of::<u32>() as u32;
    // SAFETY: status points to a writable u32; the descriptor is live.
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast::<c_void>(),
            &mut status_length,
            null_mut(),
        )
    } == 0
    {
        return Err(last_error("query status"));
    }
    let status = u16::try_from(status).map_err(|_| "HTTP status out of range".to_string())?;

    let mut header_bytes: u32 = 0;
    // SAFETY: a sizing call with a null buffer is the documented way to get
    // the required length of the raw response headers.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            null_mut(),
            &mut header_bytes,
            null_mut(),
        );
    }
    // SAFETY: GetLastError has no preconditions.
    if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
        return Err(last_error("size response headers"));
    }
    if header_bytes as usize > MAX_HEADER_BYTES * 2 {
        return Err("response headers exceed 64 KiB".into());
    }
    let mut raw_headers = vec![0u16; (header_bytes as usize).div_ceil(2) + 1];
    let mut raw_header_bytes = (raw_headers.len() * size_of::<u16>()) as u32;
    // SAFETY: raw_headers is writable for raw_header_bytes bytes.
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            raw_headers.as_mut_ptr().cast::<c_void>(),
            &mut raw_header_bytes,
            null_mut(),
        )
    } == 0
    {
        return Err(last_error("read response headers"));
    }
    let units = (raw_header_bytes as usize / size_of::<u16>()).min(raw_headers.len());
    let header_text = String::from_utf16_lossy(&raw_headers[..units]);
    let headers = parse_response_headers(&header_text)?;

    sink.on_response(status, &headers)?;
    let mut received = 0usize;
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let mut available: u32 = 0;
        // SAFETY: request is live and available is writable.
        if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 {
            return Err(last_error("query response size"));
        }
        if available == 0 {
            break;
        }
        let to_read = available.min(chunk.len() as u32);
        let mut read: u32 = 0;
        // SAFETY: chunk is writable for to_read bytes.
        if unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                to_read,
                &mut read,
            )
        } == 0
        {
            return Err(last_error("read response body"));
        }
        if read == 0 {
            break;
        }
        received = received.saturating_add(read as usize);
        if received > max_response_body {
            return Err(format!(
                "HTTP response body exceeds the {max_response_body}-byte limit"
            ));
        }
        sink.on_chunk(&chunk[..read as usize])?;
    }
    Ok((status, headers))
}

#[cfg(target_os = "android")]
fn android_system_proxy_configured(host: &str) -> bool {
    let Ok(android) = std::panic::catch_unwind(ndk_context::android_context) else {
        return false;
    };
    // SAFETY: ndk-context holds the JavaVM pointer installed by the runtime.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(android.vm().cast()) }) else {
        return false;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return false;
    };
    let result = (|| -> Option<bool> {
        use jni::objects::JValue;
        let selector_class = env.find_class("java/net/ProxySelector").ok()?;
        let selector = env
            .call_static_method(
                &selector_class,
                "getDefault",
                "()Ljava/net/ProxySelector;",
                &[],
            )
            .ok()?
            .l()
            .ok()?;
        if selector.is_null() {
            return Some(false);
        }
        let uri_text = env.new_string(format!("https://{host}/")).ok()?;
        let uri_class = env.find_class("java/net/URI").ok()?;
        let uri = env
            .call_static_method(
                &uri_class,
                "create",
                "(Ljava/lang/String;)Ljava/net/URI;",
                &[JValue::Object(&uri_text)],
            )
            .ok()?
            .l()
            .ok()?;
        let list = env
            .call_method(
                &selector,
                "select",
                "(Ljava/net/URI;)Ljava/util/List;",
                &[JValue::Object(&uri)],
            )
            .ok()?
            .l()
            .ok()?;
        if list.is_null() {
            return Some(false);
        }
        let size = env.call_method(&list, "size", "()I", &[]).ok()?.i().ok()?;
        if size <= 0 {
            return Some(false);
        }
        let proxy = env
            .call_method(&list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(0)])
            .ok()?
            .l()
            .ok()?;
        if proxy.is_null() {
            return Some(false);
        }
        let address = env
            .call_method(&proxy, "address", "()Ljava/net/SocketAddress;", &[])
            .ok()?
            .l()
            .ok()?;
        Some(!address.is_null())
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result.unwrap_or(false)
}

#[cfg(target_os = "android")]
fn send(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    if android_system_proxy_configured(&target.host) {
        send_android_proxy(
            target,
            method,
            header_text,
            body,
            max_response_body,
            resolved,
            sink,
        )
    } else {
        send_rustls(
            target,
            method,
            header_text,
            body,
            max_response_body,
            resolved,
            sink,
        )
    }
}

#[cfg(target_os = "android")]
fn send_android_proxy(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    // Proxy transport: HttpURLConnection uses the Android system proxy, so
    // the proxy resolves the allow-listed hostname instead of this process.
    let _ = resolved;
    let android = std::panic::catch_unwind(ndk_context::android_context)
        .map_err(|_| "Android HTTPS transport is unavailable: missing JVM context".to_string())?;
    // SAFETY: ndk-context holds the JavaVM pointer installed once by the
    // Bern Android runtime when the engine starts.
    let vm = unsafe { jni::JavaVM::from_raw(android.vm().cast()) }
        .map_err(|error| format!("Android HTTPS transport failed to open the JVM: {error}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|error| format!("Android HTTPS transport failed to attach thread: {error}"))?;
    let url = format!("https://{}:{}{}", target.host, target.port, target.path);
    android_request(
        &mut env,
        &url,
        method,
        header_text,
        body,
        max_response_body,
        sink,
    )
}

#[cfg(target_os = "android")]
fn jni_failure(env: &mut jni::JNIEnv<'_>, error: jni::errors::Error, stage: &str) -> String {
    use jni::objects::JString;
    let pending = env.exception_occurred().ok();
    let _ = env.exception_clear();
    if let Some(throwable) = pending {
        let mut described = None;
        if let Ok(value) = env.call_method(&throwable, "toString", "()Ljava/lang/String;", &[]) {
            if let Ok(object) = value.l() {
                let text = JString::from(object);
                if let Ok(java) = env.get_string(&text) {
                    described = Some(String::from(java));
                }
            }
        }
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        if let Some(text) = described {
            return format!("Android HTTPS {stage}: {text}");
        }
    }
    format!("Android HTTPS {stage}: {error}")
}

#[cfg(target_os = "android")]
fn android_request(
    env: &mut jni::JNIEnv<'_>,
    url: &str,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    use jni::objects::JValue;
    let url_class = env
        .find_class("java/net/URL")
        .map_err(|error| jni_failure(env, error, "find java.net.URL"))?;
    let url_text = env
        .new_string(url)
        .map_err(|error| jni_failure(env, error, "encode URL"))?;
    let url_object = env
        .new_object(
            &url_class,
            "(Ljava/lang/String;)V",
            &[JValue::Object(&url_text)],
        )
        .map_err(|error| jni_failure(env, error, "create java.net.URL"))?;
    let connection = env
        .call_method(
            &url_object,
            "openConnection",
            "()Ljava/net/URLConnection;",
            &[],
        )
        .and_then(|value| value.l())
        .map_err(|error| jni_failure(env, error, "openConnection"))?;
    let result = android_exchange(
        env,
        &connection,
        method,
        header_text,
        body,
        max_response_body,
        sink,
    );
    let _ = env.call_method(&connection, "disconnect", "()V", &[]);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result
}

#[cfg(target_os = "android")]
fn android_exchange(
    env: &mut jni::JNIEnv<'_>,
    connection: &jni::objects::JObject<'_>,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    use jni::objects::{JString, JValue};
    env.call_method(
        connection,
        "setConnectTimeout",
        "(I)V",
        &[JValue::Int(15_000)],
    )
    .map_err(|error| jni_failure(env, error, "set connect timeout"))?;
    env.call_method(connection, "setReadTimeout", "(I)V", &[JValue::Int(30_000)])
        .map_err(|error| jni_failure(env, error, "set read timeout"))?;
    env.call_method(
        connection,
        "setInstanceFollowRedirects",
        "(Z)V",
        &[JValue::Bool(0)],
    )
    .map_err(|error| jni_failure(env, error, "disable redirects"))?;
    let method_text = env
        .new_string(method)
        .map_err(|error| jni_failure(env, error, "encode method"))?;
    env.call_method(
        connection,
        "setRequestMethod",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&method_text)],
    )
    .map_err(|error| jni_failure(env, error, "set request method"))?;
    for line in header_text.split("\r\n").filter(|line| !line.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim_start();
        let name_text = env
            .new_string(name)
            .map_err(|error| jni_failure(env, error, "encode header name"))?;
        let value_text = env
            .new_string(value)
            .map_err(|error| jni_failure(env, error, "encode header value"))?;
        env.call_method(
            connection,
            "setRequestProperty",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&name_text), JValue::Object(&value_text)],
        )
        .map_err(|error| jni_failure(env, error, "set request header"))?;
    }
    if !body.is_empty() {
        env.call_method(connection, "setDoOutput", "(Z)V", &[JValue::Bool(1)])
            .map_err(|error| jni_failure(env, error, "enable request body"))?;
        let output = env
            .call_method(
                connection,
                "getOutputStream",
                "()Ljava/io/OutputStream;",
                &[],
            )
            .and_then(|value| value.l())
            .map_err(|error| jni_failure(env, error, "open request body"))?;
        let bytes = env
            .byte_array_from_slice(body)
            .map_err(|error| jni_failure(env, error, "copy request body"))?;
        env.call_method(&output, "write", "([B)V", &[JValue::Object(&bytes)])
            .map_err(|error| jni_failure(env, error, "write request body"))?;
        env.call_method(&output, "flush", "()V", &[])
            .map_err(|error| jni_failure(env, error, "flush request body"))?;
        env.call_method(&output, "close", "()V", &[])
            .map_err(|error| jni_failure(env, error, "close request body"))?;
    }
    let status = env
        .call_method(connection, "getResponseCode", "()I", &[])
        .and_then(|value| value.i())
        .map_err(|error| jni_failure(env, error, "read status"))?;
    let status = u16::try_from(status).map_err(|_| "HTTP status out of range".to_string())?;

    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let mut header_bytes = 0usize;
    let mut header_count = 0usize;
    for index in 0..512 {
        let key = env
            .call_method(
                connection,
                "getHeaderFieldKey",
                "(I)Ljava/lang/String;",
                &[JValue::Int(index)],
            )
            .and_then(|value| value.l())
            .map_err(|error| jni_failure(env, error, "read response header name"))?;
        let value = env
            .call_method(
                connection,
                "getHeaderField",
                "(I)Ljava/lang/String;",
                &[JValue::Int(index)],
            )
            .and_then(|value| value.l())
            .map_err(|error| jni_failure(env, error, "read response header value"))?;
        if key.is_null() && value.is_null() {
            break;
        }
        if key.is_null() || value.is_null() {
            continue;
        }
        let key: String = env
            .get_string(&JString::from(key))
            .map_err(|error| jni_failure(env, error, "decode response header name"))?
            .into();
        let value: String = env
            .get_string(&JString::from(value))
            .map_err(|error| jni_failure(env, error, "decode response header value"))?
            .into();
        let name = key.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name.is_empty() {
            continue;
        }
        header_count += 1;
        header_bytes = header_bytes
            .saturating_add(name.len())
            .saturating_add(value.len())
            .saturating_add(4);
        if header_count > MAX_HEADER_COUNT || header_bytes > MAX_HEADER_BYTES {
            return Err("response headers exceed the 64 KiB / 128-entry limit".into());
        }
        headers
            .entry(name)
            .and_modify(|existing| {
                existing.push('\n');
                existing.push_str(&value);
            })
            .or_insert(value);
    }

    let stream = if status >= 400 {
        let stream = env
            .call_method(connection, "getErrorStream", "()Ljava/io/InputStream;", &[])
            .and_then(|value| value.l())
            .map_err(|error| jni_failure(env, error, "open error stream"))?;
        if stream.is_null() { None } else { Some(stream) }
    } else {
        match env
            .call_method(connection, "getInputStream", "()Ljava/io/InputStream;", &[])
            .and_then(|value| value.l())
        {
            Ok(stream) => {
                if stream.is_null() {
                    None
                } else {
                    Some(stream)
                }
            }
            Err(error) => {
                let message = jni_failure(env, error, "open response stream");
                let fallback = env
                    .call_method(connection, "getErrorStream", "()Ljava/io/InputStream;", &[])
                    .and_then(|value| value.l())
                    .ok();
                match fallback {
                    Some(stream) if !stream.is_null() => Some(stream),
                    _ => return Err(message),
                }
            }
        }
    };
    sink.on_response(status, &headers)?;
    let Some(stream) = stream else {
        return Ok((status, headers));
    };
    let chunk = env
        .new_byte_array(16 * 1024)
        .map_err(|error| jni_failure(env, error, "allocate read buffer"))?;
    let mut buffer = [0i8; 16 * 1024];
    let mut received = 0usize;
    loop {
        let read = env
            .call_method(&stream, "read", "([B)I", &[JValue::Object(&chunk)])
            .and_then(|value| value.i())
            .map_err(|error| jni_failure(env, error, "read response body"))?;
        if read < 0 {
            break;
        }
        if read == 0 {
            continue;
        }
        let read = read as usize;
        if read > buffer.len() {
            return Err("HTTP response read overflow".into());
        }
        env.get_byte_array_region(&chunk, 0, &mut buffer[..read])
            .map_err(|error| jni_failure(env, error, "copy response body"))?;
        received = received.saturating_add(read);
        if received > max_response_body {
            return Err(format!(
                "HTTP response body exceeds the {max_response_body}-byte limit"
            ));
        }
        let bytes: Vec<u8> = buffer[..read].iter().map(|byte| *byte as u8).collect();
        sink.on_chunk(&bytes)?;
    }
    let _ = env.call_method(&stream, "close", "()V", &[]);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    Ok((status, headers))
}

#[cfg(target_os = "linux")]
fn platform_root_ders() -> Vec<Vec<u8>> {
    for path in [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/ca-bundle.pem",
        "/etc/ssl/cert.pem",
        "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let certs = parse_certificates(&bytes);
        if !certs.is_empty() {
            return certs;
        }
    }
    Vec::new()
}

/// Decode system root certificates that may be PEM bundles (Linux CA files,
/// Android `cacerts/<hash>.0`) or a single raw DER certificate.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn parse_certificates(bytes: &[u8]) -> Vec<Vec<u8>> {
    const BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
    const END: &[u8] = b"-----END CERTIFICATE-----";
    let mut certs = Vec::new();
    let mut rest = bytes;
    while let Some(start) = rest.windows(BEGIN.len()).position(|window| window == BEGIN) {
        let after = &rest[start + BEGIN.len()..];
        let Some(end) = after.windows(END.len()).position(|window| window == END) else {
            break;
        };
        if let Ok(der) = crate::crypto::base64_decode(&after[..end])
            && !der.is_empty()
        {
            certs.push(der);
        }
        rest = &after[end + END.len()..];
    }
    if certs.is_empty() && bytes.first() == Some(&0x30) {
        certs.push(bytes.to_vec());
    }
    certs
}

#[cfg(windows)]
fn platform_root_ders() -> Vec<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::{
        CERT_CONTEXT, CERT_STORE_OPEN_EXISTING_FLAG, CERT_STORE_PROV_SYSTEM_W,
        CERT_STORE_READONLY_FLAG, CERT_SYSTEM_STORE_CURRENT_USER, CERT_SYSTEM_STORE_LOCAL_MACHINE,
        CertCloseStore, CertEnumCertificatesInStore, CertOpenStore,
    };
    let store_name: Vec<u16> = "ROOT\0".encode_utf16().collect();
    let mut store = std::ptr::null_mut();
    for location in [
        CERT_SYSTEM_STORE_CURRENT_USER,
        CERT_SYSTEM_STORE_LOCAL_MACHINE,
    ] {
        let flags = CERT_STORE_READONLY_FLAG | CERT_STORE_OPEN_EXISTING_FLAG | location;
        // SAFETY: provider is a valid system-store provider and the name is a
        // NUL-terminated UTF-16 string valid for the duration of the call.
        let opened = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                0,
                0,
                flags,
                store_name.as_ptr().cast(),
            )
        };
        if !opened.is_null() {
            store = opened;
            break;
        }
    }
    if store.is_null() {
        return Vec::new();
    }
    let mut certs = Vec::new();
    let mut context: *const CERT_CONTEXT = std::ptr::null();
    loop {
        // SAFETY: CertEnumCertificatesInStore frees the previous context and
        // returns the next one or null at the end of the store.
        let next = unsafe { CertEnumCertificatesInStore(store, context) };
        if next.is_null() {
            break;
        }
        context = next;
        // SAFETY: next is a live CERT_CONTEXT owned by the enumeration.
        let entry = unsafe { &*next };
        if !entry.pbCertEncoded.is_null() && entry.cbCertEncoded > 0 {
            // SAFETY: the encoded certificate buffer is valid for its length.
            let der = unsafe {
                std::slice::from_raw_parts(entry.pbCertEncoded, entry.cbCertEncoded as usize)
            };
            certs.push(der.to_vec());
        }
    }
    // SAFETY: store was opened above and is closed exactly once.
    unsafe {
        CertCloseStore(store, 0);
    }
    certs
}

#[cfg(target_os = "android")]
fn platform_root_ders() -> Vec<Vec<u8>> {
    let mut certs = Vec::new();
    for dir in [
        "/apex/com.android.conscrypt/cacerts",
        "/apex/com.android.runtime/etc/security/cacerts",
        "/system/etc/security/cacerts",
    ] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                certs.extend(parse_certificates(&bytes));
            }
        }
        if !certs.is_empty() {
            break;
        }
    }
    certs
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    // The ring provider is pinned by the offline dependency set and does not
    // ship post-quantum KX; keep it explicit while using the recommended
    // builder_with_provider path.
    rustls::crypto::ring::default_provider()
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn tls_config() -> Result<std::sync::Arc<rustls::ClientConfig>, String> {
    use std::sync::{Arc, OnceLock};
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            let mut loaded = 0usize;
            for der in platform_root_ders() {
                if roots
                    .add(rustls::pki_types::CertificateDer::from(der))
                    .is_ok()
                {
                    loaded += 1;
                }
            }
            if loaded == 0 {
                return Err("HTTPS transport failed: no system CA certificates found".into());
            }
            let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(ring_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|error| format!("HTTPS TLS config failed: {error}"))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Ok(Arc::new(config))
        })
        .clone()
}

#[cfg(any(windows, target_os = "linux", target_os = "android", test))]
fn read_http_line<R: std::io::BufRead>(reader: &mut R, max_len: usize) -> Result<String, String> {
    let mut line = Vec::new();
    loop {
        let available = reader
            .fill_buf()
            .map_err(|error| format!("HTTPS read failed: {error}"))?;
        if available.is_empty() {
            if line.is_empty() {
                return Err("unexpected end of HTTP response".into());
            }
            break;
        }
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            line.extend_from_slice(&available[..=position]);
            let consume = position + 1;
            reader.consume(consume);
            break;
        }
        let consume = available.len();
        line.extend_from_slice(available);
        reader.consume(consume);
        if line.len() > max_len {
            return Err("HTTP response line exceeds limit".into());
        }
    }
    if line.len() > max_len {
        return Err("HTTP response line exceeds limit".into());
    }
    Ok(String::from_utf8_lossy(&line)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}

#[cfg(any(windows, target_os = "linux", target_os = "android", test))]
fn read_chunked_body<R: std::io::BufRead>(
    reader: &mut R,
    max_bytes: usize,
    sink: &mut dyn ResponseSink,
) -> Result<u64, String> {
    let mut total: u64 = 0;
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let line = read_http_line(reader, 1024)?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = u64::from_str_radix(size_text, 16)
            .map_err(|_| format!("invalid HTTP chunk size `{size_text}`"))?;
        if size == 0 {
            loop {
                let trailer = read_http_line(reader, MAX_HEADER_BYTES)?;
                if trailer.is_empty() {
                    break;
                }
            }
            break;
        }
        if total.saturating_add(size) > max_bytes as u64 {
            return Err(format!(
                "HTTP response body exceeds the {max_bytes}-byte limit"
            ));
        }
        let mut remaining = size;
        while remaining > 0 {
            let to_read = (remaining as usize).min(buffer.len());
            let read = reader
                .read(&mut buffer[..to_read])
                .map_err(|error| format!("HTTPS read failed: {error}"))?;
            if read == 0 {
                return Err("connection closed inside chunked response body".into());
            }
            sink.on_chunk(&buffer[..read])?;
            total = total.saturating_add(read as u64);
            remaining -= read as u64;
        }
        let ending = read_http_line(reader, 16)?;
        if !ending.is_empty() {
            return Err("malformed HTTP chunk terminator".into());
        }
    }
    Ok(total)
}

#[cfg(any(windows, target_os = "linux", target_os = "android", test))]
fn read_plain_body<R: std::io::Read>(
    reader: &mut R,
    expected_len: Option<u64>,
    max_bytes: usize,
    sink: &mut dyn ResponseSink,
) -> Result<u64, String> {
    let mut total: u64 = 0;
    let mut buffer = [0u8; 16 * 1024];
    loop {
        if let Some(expected) = expected_len
            && total >= expected
        {
            break;
        }
        let to_read = match expected_len {
            Some(expected) => ((expected - total) as usize).min(buffer.len()),
            None => buffer.len(),
        };
        if to_read == 0 {
            break;
        }
        let read = reader
            .read(&mut buffer[..to_read])
            .map_err(|error| format!("HTTPS read failed: {error}"))?;
        if read == 0 {
            if let Some(expected) = expected_len
                && total < expected
            {
                return Err(format!(
                    "connection closed after {total} of {expected} response body bytes"
                ));
            }
            break;
        }
        let next = total.saturating_add(read as u64);
        if next > max_bytes as u64 {
            return Err(format!(
                "HTTP response body exceeds the {max_bytes}-byte limit"
            ));
        }
        sink.on_chunk(&buffer[..read])?;
        total = next;
    }
    Ok(total)
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn send_rustls(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    use std::io::{BufReader, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let address = format!("{}:{}", target.host, target.port);
    let addresses: Vec<SocketAddr> = match resolved {
        Some(addresses) => addresses.to_vec(),
        None => resolve_target_addresses(target)?,
    };
    if addresses.is_empty() {
        return Err("DNS resolution returned no addresses".into());
    }
    let mut last_error = None;
    let mut tcp = None;
    for resolved in addresses {
        match TcpStream::connect_timeout(&resolved, Duration::from_secs(10)) {
            Ok(stream) => {
                tcp = Some(stream);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let tcp = tcp.ok_or_else(|| {
        format!(
            "HTTPS connect to {address} failed: {}",
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "no address".into())
        )
    })?;
    tcp.set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| format!("HTTPS set read timeout failed: {error}"))?;
    tcp.set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|error| format!("HTTPS set write timeout failed: {error}"))?;

    let server_name = rustls::pki_types::ServerName::try_from(target.host.clone())
        .map_err(|error| format!("invalid TLS server name `{}`: {error}", target.host))?;
    let connection = rustls::ClientConnection::new(tls_config()?, server_name)
        .map_err(|error| format!("HTTPS TLS setup failed: {error}"))?;
    let mut tls = rustls::StreamOwned::new(connection, tcp);

    let host_header = if target.port == 443 {
        target.host.clone()
    } else {
        format!("{}:{}", target.host, target.port)
    };
    let has_header = |name: &str| {
        header_text.lines().any(|line| {
            line.split_once(':')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        })
    };
    let mut request = format!(
        "{method} {} HTTP/1.1\r\nHost: {host_header}\r\n",
        target.path
    );
    if !has_header("user-agent") {
        request.push_str("User-Agent: Sulafat/0.3\r\n");
    }
    if !has_header("accept-encoding") {
        request.push_str("Accept-Encoding: identity\r\n");
    }
    if !header_text.is_empty() {
        request.push_str(header_text);
        request.push_str("\r\n");
    }
    if !body.is_empty() {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("Connection: close\r\n\r\n");
    tls.write_all(request.as_bytes())
        .map_err(|error| format!("HTTPS write failed: {error}"))?;
    if !body.is_empty() {
        tls.write_all(body)
            .map_err(|error| format!("HTTPS write failed: {error}"))?;
    }
    tls.flush()
        .map_err(|error| format!("HTTPS flush failed: {error}"))?;

    let mut reader = BufReader::new(tls);
    let mut raw_headers = String::new();
    loop {
        let line = read_http_line(&mut reader, MAX_HEADER_BYTES)?;
        raw_headers.push_str(&line);
        raw_headers.push_str("\r\n");
        if line.is_empty() {
            break;
        }
        if raw_headers.len() > MAX_HEADER_BYTES * 2 {
            return Err("response headers exceed 64 KiB".into());
        }
    }
    let status = raw_headers
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| "invalid HTTP status line".to_string())?;
    let headers = parse_response_headers(&raw_headers)?;
    sink.on_response(status, &headers)?;

    if method.eq_ignore_ascii_case("HEAD") || status == 204 || status == 304 {
        return Ok((status, headers));
    }
    let chunked = headers
        .get("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    let content_length = headers
        .get("content-length")
        .and_then(|value| value.trim().parse::<u64>().ok());
    if chunked {
        read_chunked_body(&mut reader, max_response_body, sink)?;
    } else {
        read_plain_body(&mut reader, content_length, max_response_body, sink)?;
    }
    Ok((status, headers))
}

#[cfg(target_os = "linux")]
fn send(
    target: &HttpsTarget,
    method: &str,
    header_text: &str,
    body: &[u8],
    max_response_body: usize,
    resolved: Option<&[SocketAddr]>,
    sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    send_rustls(
        target,
        method,
        header_text,
        body,
        max_response_body,
        resolved,
        sink,
    )
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
fn send(
    _target: &HttpsTarget,
    _method: &str,
    _header_text: &str,
    _body: &[u8],
    _max_response_body: usize,
    _resolved: Option<&[SocketAddr]>,
    _sink: &mut dyn ResponseSink,
) -> Result<(u16, BTreeMap<String, String>), String> {
    Err("host.http is unavailable on this platform: no HTTPS transport".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parser_requires_https_and_normalizes_default_port() {
        let target =
            parse_https_target("https://MUSIC.163.com:443/eapi//api/cloudsearch/pc?x=1").unwrap();
        assert_eq!(target.host, "music.163.com");
        assert_eq!(target.port, 443);
        assert_eq!(target.path, "/eapi//api/cloudsearch/pc?x=1");
        assert_eq!(parse_https_target("https://example.com").unwrap().path, "/");
        for bad in [
            "http://music.163.com/",
            "https://user@music.163.com/",
            "https://music.163.com\\@evil.com/",
            "https://evil.com\\@music.163.com/",
            "https://music.163.com:0/",
            "https://music.163.com:99999/",
            "https:///missing",
        ] {
            assert!(parse_https_target(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn network_policy_matches_manifest_hosts_ports_and_public_suffix_rules() {
        let mut permissions = Permissions::default();
        assert_eq!(
            authorize_target(
                &permissions,
                &HttpsTarget {
                    host: "music.163.com".into(),
                    port: 443,
                    path: "/".into()
                }
            ),
            Err("Network permission required".into())
        );
        permissions.network = vec!["music.163.com".into(), "*.music.126.net".into()];
        let allowed = HttpsTarget {
            host: "music.163.com".into(),
            port: 443,
            path: "/".into(),
        };
        assert!(authorize_target(&permissions, &allowed).is_ok());
        let wrong_port = HttpsTarget {
            port: 8443,
            ..allowed.clone()
        };
        assert_eq!(
            authorize_target(&permissions, &wrong_port),
            Err("Network permission denied".into())
        );
        let apex = HttpsTarget {
            host: "music.126.net".into(),
            ..allowed.clone()
        };
        assert!(authorize_target(&permissions, &apex).is_ok());
        let subdomain = HttpsTarget {
            host: "p2.music.126.net".into(),
            ..allowed
        };
        assert!(authorize_target(&permissions, &subdomain).is_ok());
    }

    #[test]
    fn fake_ip_range_is_allowed_as_proxy_resolution() {
        assert!(is_fake_ip("198.18.0.1".parse().unwrap()));
        assert!(is_fake_ip("198.19.255.254".parse().unwrap()));
        assert!(!is_fake_ip("198.20.0.1".parse().unwrap()));
        assert!(!is_fake_ip("198.17.255.255".parse().unwrap()));
        assert!(!is_fake_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_fake_ip(
            "2606:2800:220:1:248:1893:25c8:1946".parse().unwrap()
        ));
    }

    #[test]
    fn explicit_fake_ip_policy_controls_resolved_address_validation() {
        let deny = FakeIpPolicy::default();
        assert!(!ip_allowed_by_policy("198.18.0.1".parse().unwrap(), &deny));
        assert!(ip_allowed_by_policy("8.8.8.8".parse().unwrap(), &deny));
        assert!(!ip_allowed_by_policy("127.0.0.1".parse().unwrap(), &deny));

        let configured = FakeIpPolicy {
            mode: FakeIpMode::Configured,
            ranges: vec![parse_ipv4_cidr("198.18.0.0/16").unwrap()],
        };
        assert!(ip_allowed_by_policy(
            "198.18.0.1".parse().unwrap(),
            &configured
        ));
        assert!(ip_allowed_by_policy(
            "198.18.255.254".parse().unwrap(),
            &configured
        ));
        assert!(!ip_allowed_by_policy(
            "198.19.0.1".parse().unwrap(),
            &configured
        ));
        assert!(ip_allowed_by_policy(
            "198.20.0.1".parse().unwrap(),
            &configured
        ));
        assert!(!ip_allowed_by_policy(
            "10.0.0.1".parse().unwrap(),
            &configured
        ));
        assert!(!ip_allowed_by_policy(
            "127.0.0.1".parse().unwrap(),
            &configured
        ));
        assert!(ip_allowed_by_policy(
            "1.1.1.1".parse().unwrap(),
            &configured
        ));

        let allow_all = FakeIpPolicy {
            mode: FakeIpMode::AllowAll,
            ranges: Vec::new(),
        };
        assert!(ip_allowed_by_policy(
            "198.18.0.1".parse().unwrap(),
            &allow_all
        ));
        assert!(!ip_allowed_by_policy(
            "10.0.0.1".parse().unwrap(),
            &allow_all
        ));
        assert!(!ip_allowed_by_policy(
            "169.254.169.254".parse().unwrap(),
            &allow_all
        ));
        assert!(!ip_allowed_by_policy(
            "100.64.0.1".parse().unwrap(),
            &allow_all
        ));
        assert!(!ip_allowed_by_policy(
            "fd12:3456::1".parse().unwrap(),
            &allow_all
        ));

        let mixed: Vec<SocketAddr> = vec![
            "93.184.216.34:443".parse().unwrap(),
            "198.18.0.1:443".parse().unwrap(),
        ];
        assert!(validate_resolved_addresses(&mixed, &deny).is_err());
        assert!(validate_resolved_addresses(&mixed, &configured).is_ok());
        let public_and_private: Vec<SocketAddr> = vec![
            "93.184.216.34:443".parse().unwrap(),
            "10.0.0.1:443".parse().unwrap(),
        ];
        assert!(validate_resolved_addresses(&public_and_private, &configured).is_err());
        assert!(validate_resolved_addresses(&public_and_private, &allow_all).is_err());
        assert!(parse_ipv4_cidr("198.18.0.0/33").is_none());
        assert!(parse_ipv4_cidr("not-a-cidr").is_none());
    }

    #[test]
    fn credential_headers_only_reach_the_primary_domain() {
        let permissions = Permissions {
            network: vec![
                "music.163.com".into(),
                "*.music.126.net".into(),
                "interface3.music.163.com".into(),
            ],
            ..Permissions::default()
        };
        let allowed = parse_https_target("https://interface3.music.163.com/x").unwrap();
        let mut headers = BTreeMap::new();
        headers.insert("Cookie".into(), "MUSIC_U=secret".into());
        headers.insert("Authorization".into(), "Bearer x".into());
        strip_cross_origin_credentials(&mut headers, &allowed, &permissions);
        assert!(headers.contains_key("Cookie"));
        assert!(headers.contains_key("Authorization"));

        let other = parse_https_target("https://p1.music.126.net/a.jpg").unwrap();
        let mut headers = BTreeMap::new();
        headers.insert("Cookie".into(), "MUSIC_U=secret".into());
        headers.insert("Authorization".into(), "Bearer x".into());
        headers.insert("X-Api-Key".into(), "key".into());
        headers.insert("User-Agent".into(), "Sulafat".into());
        strip_cross_origin_credentials(&mut headers, &other, &permissions);
        assert!(!headers.contains_key("Cookie"));
        assert!(!headers.contains_key("Authorization"));
        assert!(!headers.contains_key("X-Api-Key"));
        assert_eq!(
            headers.get("User-Agent").map(String::as_str),
            Some("Sulafat")
        );
    }

    #[test]
    fn headers_are_filtered_and_response_duplicates_are_joined() {
        let mut request = BTreeMap::new();
        request.insert("Host".into(), "evil.example".into());
        request.insert("Content-Length".into(), "999".into());
        request.insert("Connection".into(), "close".into());
        request.insert("Cookie".into(), "MUSIC_U=secret".into());
        request.insert(
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        let prepared = prepare_headers(&request).unwrap();
        assert!(!prepared.contains("Host"));
        assert!(!prepared.contains("Content-Length"));
        assert!(!prepared.contains("Connection"));
        assert!(prepared.contains("Cookie: MUSIC_U=secret"));
        assert!(prepared.contains("Content-Type: application/x-www-form-urlencoded"));
        let mut bad = BTreeMap::new();
        bad.insert("X-Test".into(), "ok\r\nInjected: yes".into());
        assert!(prepare_headers(&bad).is_err());

        let parsed = parse_response_headers(
            "HTTP/1.1 200 OK\r\nSet-Cookie: MUSIC_U=a; Path=/; HttpOnly\r\nSet-Cookie: NMTID=b; Path=/\r\nX-Trace: one\r\n\r\n",
        )
        .unwrap();
        assert_eq!(
            parsed["set-cookie"],
            "MUSIC_U=a; Path=/; HttpOnly\nNMTID=b; Path=/"
        );
        assert_eq!(parsed["x-trace"], "one");
    }

    #[test]
    fn linux_body_readers_decode_chunked_and_length_limited_bodies() {
        let mut chunked = std::io::BufReader::new(std::io::Cursor::new(
            b"4\r\nWiki\r\n5;ext=1\r\npedia\r\n0\r\nX-Trailer: yes\r\n\r\n".to_vec(),
        ));
        let mut sink = CollectBody { body: Vec::new() };
        let total = read_chunked_body(&mut chunked, 1024, &mut sink).unwrap();
        assert_eq!(sink.body, b"Wikipedia");
        assert_eq!(total, 9);

        let mut too_big = std::io::BufReader::new(std::io::Cursor::new(
            b"10\r\n0123456789abcdef\r\n0\r\n\r\n".to_vec(),
        ));
        let mut sink = CollectBody { body: Vec::new() };
        assert!(read_chunked_body(&mut too_big, 8, &mut sink).is_err());

        let mut plain = std::io::Cursor::new(b"hello world".to_vec());
        let mut sink = CollectBody { body: Vec::new() };
        let total = read_plain_body(&mut plain, Some(5), 1024, &mut sink).unwrap();
        assert_eq!(sink.body, b"hello");
        assert_eq!(total, 5);

        let mut truncated = std::io::Cursor::new(b"hello".to_vec());
        let mut sink = CollectBody { body: Vec::new() };
        assert!(read_plain_body(&mut truncated, Some(10), 1024, &mut sink).is_err());

        let mut unframed = std::io::Cursor::new(b"stream".to_vec());
        let mut sink = CollectBody { body: Vec::new() };
        assert_eq!(
            read_plain_body(&mut unframed, None, 1024, &mut sink).unwrap(),
            6
        );
        assert_eq!(sink.body, b"stream");
    }

    #[test]
    #[ignore = "requires outbound network access to music.163.com"]
    fn live_https_stream_sink_smoke() {
        let permissions = Permissions {
            network: vec!["music.163.com".into()],
            ..Permissions::default()
        };
        let mut chunks = 0usize;
        let mut received = 0usize;
        let mut status_seen = 0u16;
        let total = crate::download_media_stream(
            &permissions,
            "https://music.163.com/",
            BTreeMap::new(),
            8 * 1024 * 1024,
            |status, _headers| {
                status_seen = status;
                Ok(())
            },
            |chunk| {
                chunks += 1;
                received += chunk.len();
                Ok(())
            },
        )
        .expect("streaming HTTPS request should succeed");
        assert_eq!(status_seen, 200);
        assert!(chunks > 0);
        assert!(received > 0);
        assert_eq!(total, received as u64);
    }

    #[test]
    #[ignore = "requires outbound network access to music.163.com"]
    fn live_https_permission_smoke() {
        let permissions = Permissions {
            network: vec!["music.163.com".into()],
            ..Permissions::default()
        };
        let response = request(
            &permissions,
            HttpRequest {
                url: "https://music.163.com/".into(),
                method: "GET".into(),
                headers: BTreeMap::new(),
                body: Vec::new(),
            },
        )
        .expect("HTTPS request should succeed");
        println!("status={} bytes={}", response.status, response.body.len());
        assert!(response.status == 200 || response.status == 302 || response.status == 301);
    }

    #[test]
    fn parse_certificates_reads_pem_bundles_and_raw_der() {
        let der_one = vec![0x30, 0x03, 0x02, 0x01, 0x01];
        let der_two = vec![0x30, 0x03, 0x02, 0x01, 0x02];
        let pem = "# Android-style cacerts file\n-----BEGIN CERTIFICATE-----\nMAMCAQE=\n-----END CERTIFICATE-----\n-----BEGIN CERTIFICATE-----\nMAMCAQI=\n-----END CERTIFICATE-----\n";
        assert_eq!(
            parse_certificates(pem.as_bytes()),
            vec![der_one.clone(), der_two]
        );
        assert_eq!(parse_certificates(&der_one), vec![der_one]);
        assert!(parse_certificates(b"not a certificate").is_empty());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn platform_tls_config_loads_system_roots() {
        if let Err(error) = tls_config() {
            panic!("tls_config failed: {error}");
        }
    }
}
