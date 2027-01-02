//! Independent application update module.
//!
//! Everything related to release checks, version comparison, release notes,
//! download verification and installer hand-off lives here so the UI never
//! performs network or file operations itself. Lua plugins cannot call into
//! this module: updates are host-owned.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Public Sulafat repository shown on Settings > Updates.
pub const APP_REPO_URL: &str = "https://github.com/houmu05/sulafat";
pub const APP_RELEASES_URL: &str = "https://github.com/houmu05/sulafat/releases";
const PLAY_STORE_URL: &str = "https://play.google.com/store/apps/details?id=dev.lilt.player";
/// Public Lua plugin repository shown on Settings > Updates.
pub const PLUGIN_REPO_URL: &str = "https://github.com/houmu05/sulafat-plugins";

const APP_RELEASES_API: &str = "https://api.github.com/repos/houmu05/sulafat/releases?per_page=15";
const UPDATE_API_HOSTS: &[&str] = &["api.github.com"];
/// GitHub release downloads redirect from github.com to a release-assets
/// host; every hop still has to match this allow-list.
const UPDATE_DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "api.github.com",
];
/// Low-frequency background check interval for app and plugin updates:
/// automatic checks run at most once per 24 hours (manual checks are always
/// allowed immediately).
pub const UPDATE_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
const MAX_RELEASE_NOTES_CHARS: usize = 6000;
const MAX_UPDATE_DOWNLOAD_BYTES: usize = 256 * 1024 * 1024;

fn default_true() -> bool {
    true
}

/// Persisted update policy. The application and Lua plugin policies are
/// independent; both default to automatic checks with automatic download /
/// installation off (manual update mode).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdatePrefs {
    #[serde(default = "default_true")]
    pub app_auto_check: bool,
    #[serde(default)]
    pub app_auto_download: bool,
    #[serde(default = "default_true")]
    pub plugin_auto_check: bool,
    #[serde(default)]
    pub plugin_auto_update: bool,
    #[serde(default)]
    pub last_app_check: u64,
    #[serde(default)]
    pub last_plugin_check: u64,
    #[serde(default)]
    pub last_app_version: String,
    #[serde(default)]
    pub last_app_notes: String,
    #[serde(default)]
    pub last_app_release_url: String,
    #[serde(default)]
    pub pending_install_version: String,
    #[serde(default)]
    pub pending_install_asset: String,
    #[serde(default)]
    pub pending_install_sha256: String,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            app_auto_check: true,
            app_auto_download: false,
            plugin_auto_check: true,
            plugin_auto_update: false,
            last_app_check: 0,
            last_plugin_check: 0,
            last_app_version: String::new(),
            last_app_notes: String::new(),
            last_app_release_url: String::new(),
            pending_install_version: String::new(),
            pending_install_asset: String::new(),
            pending_install_sha256: String::new(),
        }
    }
}

impl UpdatePrefs {
    /// Drop a pending download record that no longer matches the newest
    /// release or whose file disappeared from the data directory.
    pub fn reconcile_pending_download(&mut self, data_dir: &Path) {
        if self.pending_install_version.is_empty() {
            return;
        }
        let valid = !self.last_app_version.is_empty()
            && self.pending_install_version == self.last_app_version
            && !self.pending_install_asset.is_empty()
            && update_download_path(
                data_dir,
                &self.pending_install_version,
                &self.pending_install_asset,
            )
            .is_some_and(|path| path.is_file());
        if !valid {
            self.pending_install_version.clear();
            self.pending_install_asset.clear();
            self.pending_install_sha256.clear();
        }
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// True when `last` is zero (never checked) or older than `interval`.
pub fn update_check_due(last: u64, now: u64, interval: u64) -> bool {
    last == 0 || now.saturating_sub(last) >= interval
}

pub fn current_app_version() -> &'static str {
    env!("LILT_APP_VERSION")
}

/// Split `0.3.1-beta.2` into its numeric core and pre-release identifiers
/// (None for stable). Build metadata after `+` is ignored for ordering.
pub fn parse_release_version(text: &str) -> Option<(Vec<u64>, Option<String>)> {
    let text = text.trim().trim_start_matches('v');
    let text = text.split('+').next().unwrap_or(text);
    let (core, pre) = match text.find('-') {
        Some(index) => (&text[..index], Some(text[index + 1..].to_string())),
        None => (text, None),
    };
    if core.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for segment in core.split('.') {
        if segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        parts.push(segment.parse::<u64>().ok()?);
    }
    Some((parts, pre))
}

/// Compare two SemVer-like versions with a numeric pre-release order.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let (pa, pre_a) = parse_release_version(a)?;
    let (pb, pre_b) = parse_release_version(b)?;
    for index in 0..pa.len().max(pb.len()) {
        let x = pa.get(index).copied().unwrap_or(0);
        let y = pb.get(index).copied().unwrap_or(0);
        if x != y {
            return Some(x.cmp(&y));
        }
    }
    Some(match (&pre_a, &pre_b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => compare_prerelease(x, y),
    })
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let a: Vec<&str> = a.split('.').collect();
    let b: Vec<&str> = b.split('.').collect();
    for index in 0..a.len().max(b.len()) {
        let (Some(x), Some(y)) = (a.get(index), b.get(index)) else {
            return a.len().cmp(&b.len());
        };
        let nx = x.parse::<u64>().ok();
        let ny = y.parse::<u64>().ok();
        let order = match (nx, ny) {
            (Some(nx), Some(ny)) => nx.cmp(&ny),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => x.cmp(y),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    Ordering::Equal
}

/// Compatibility name used by the earlier update check.
#[cfg(test)]
pub fn compare_release_versions(a: &str, b: &str) -> Option<Ordering> {
    compare_versions(a, b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Normalized version without the leading `v`.
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub html_url: String,
    pub assets: Vec<ReleaseAsset>,
}

fn truncate_notes(notes: &str) -> String {
    let trimmed = notes.trim();
    if trimmed.chars().count() <= MAX_RELEASE_NOTES_CHARS {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(MAX_RELEASE_NOTES_CHARS).collect();
    out.push('\n');
    out.push('…');
    out
}

/// Pick the newest non-draft release from the GitHub releases JSON array.
pub fn parse_release_info(value: &serde_json::Value) -> Option<ReleaseInfo> {
    let items = value.as_array()?;
    let mut best: Option<ReleaseInfo> = None;
    for item in items {
        if item.get("draft").and_then(serde_json::Value::as_bool) != Some(false) {
            continue;
        }
        let Some(tag) = item.get("tag_name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if parse_release_version(tag).is_none() {
            continue;
        }
        let version = tag.trim().trim_start_matches('v');
        if !is_safe_update_segment(version) {
            continue;
        }
        let newer = match &best {
            None => true,
            Some(current) => compare_versions(tag, &current.tag) == Some(Ordering::Greater),
        };
        if !newer {
            continue;
        }
        let notes = item
            .get("body")
            .and_then(serde_json::Value::as_str)
            .map(truncate_notes)
            .unwrap_or_default();
        let html_url = item
            .get("html_url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut assets = Vec::new();
        if let Some(list) = item.get("assets").and_then(serde_json::Value::as_array) {
            for asset in list {
                let Some(name) = asset.get("name").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                if !is_safe_update_segment(name) {
                    continue;
                }
                let Some(url) = asset
                    .get("browser_download_url")
                    .and_then(serde_json::Value::as_str)
                else {
                    continue;
                };
                let url = url.trim();
                if !url.starts_with("https://") {
                    continue;
                }
                assets.push(ReleaseAsset {
                    name: name.to_string(),
                    url: url.to_string(),
                    size: asset
                        .get("size")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0),
                });
            }
        }
        best = Some(ReleaseInfo {
            version: version.to_string(),
            tag: tag.trim().to_string(),
            notes,
            html_url,
            assets,
        });
    }
    best
}

/// Newest non-draft release tag (kept for the legacy check_update command).
#[cfg(test)]
pub fn pick_latest_release(value: &serde_json::Value) -> Option<String> {
    parse_release_info(value).map(|release| format!("v{}", release.version))
}

/// Human-readable comparison for the legacy update_note field.
pub fn update_note_for(current: &str, tag: &str) -> String {
    let latest = tag.trim().trim_start_matches('v');
    match compare_versions(latest, current) {
        Some(Ordering::Greater) => {
            format!("发现新版本 {latest}（当前 {current}），可在 设置 → 更新 中查看。")
        }
        Some(Ordering::Equal) => format!("已是最新版本 {current}"),
        Some(Ordering::Less) => {
            let same_core = match (
                parse_release_version(latest),
                parse_release_version(current),
            ) {
                (Some((a, pre_a)), Some((b, pre_b))) => {
                    pre_a.is_some() && pre_b.is_none() && same_version_core(&a, &b)
                }
                _ => false,
            };
            if same_core {
                format!(
                    "最新发行版为 {latest}（当前 {current}）；如需确认测试版是否更新，请到 GitHub 发布页查看。"
                )
            } else {
                format!("当前版本 {current} 比最新发行版 {latest} 更新")
            }
        }
        None => format!("最新发行版为 {latest}（无法与当前版本 {current} 比较）"),
    }
}

/// Initial status shown before any network work. A failed automatic check
/// records only the timestamp and leaves `last_app_version` empty, so it must
/// not be reported as "up to date".
pub fn initial_app_update_status(
    downloaded: bool,
    available: bool,
    latest: &str,
    checked_release: bool,
) -> String {
    if downloaded && !latest.is_empty() {
        format!("新版本 {latest} 已下载，待安装。")
    } else if available && !latest.is_empty() {
        "发现新版本。".into()
    } else if checked_release {
        "已是最新版本。".into()
    } else {
        "尚未检查更新。".into()
    }
}

pub fn same_version_core(a: &[u64], b: &[u64]) -> bool {
    for index in 0..a.len().max(b.len()) {
        if a.get(index).copied().unwrap_or(0) != b.get(index).copied().unwrap_or(0) {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum UpdatePlatform {
    WindowsX64,
    AndroidArm64,
    Linux,
    Other,
}

pub fn current_update_platform() -> UpdatePlatform {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        return UpdatePlatform::WindowsX64;
    }
    #[cfg(all(target_os = "android", target_arch = "aarch64"))]
    {
        return UpdatePlatform::AndroidArm64;
    }
    #[cfg(target_os = "linux")]
    {
        return UpdatePlatform::Linux;
    }
    #[allow(unreachable_code)]
    UpdatePlatform::Other
}

/// Whether the current platform supports in-app download and installer
/// hand-off. Only Windows does; Android and Linux only open the official
/// update channel.
pub fn app_install_supported() -> bool {
    app_update_download_supported_for(current_update_platform())
}

/// Only Windows hands a downloaded installer to the system. Android v1 is
/// deliberately conservative: it never downloads or installs an APK itself,
/// never declares REQUEST_INSTALL_PACKAGES and only opens the official update
/// channel (store page or GitHub Release) in the system browser.
pub fn app_update_download_supported_for(platform: UpdatePlatform) -> bool {
    matches!(platform, UpdatePlatform::WindowsX64)
}

/// Build-time distribution channel for Android packages. Store channels open
/// the official store page; the sideload/APK channel opens the GitHub Release
/// page. The channel is fixed at build time instead of guessed at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum DistributionChannel {
    GooglePlay,
    ThirdPartyStore,
    DirectApk,
}

#[allow(dead_code)]
pub fn distribution_channel_from_text(text: &str) -> DistributionChannel {
    match text.trim().to_ascii_lowercase().as_str() {
        "google-play" | "googleplay" | "play" => DistributionChannel::GooglePlay,
        "third-party-store" | "thirdparty" | "third-party" | "store" => {
            DistributionChannel::ThirdPartyStore
        }
        _ => DistributionChannel::DirectApk,
    }
}

pub fn current_distribution_channel() -> DistributionChannel {
    #[cfg(target_os = "android")]
    {
        return distribution_channel_from_text(env!("LILT_DISTRIBUTION_CHANNEL"));
    }
    #[allow(unreachable_code)]
    DistributionChannel::DirectApk
}

fn current_store_url() -> &'static str {
    env!("LILT_ANDROID_STORE_URL")
}

pub fn update_source_label(channel: DistributionChannel) -> &'static str {
    match channel {
        DistributionChannel::GooglePlay => "Google Play",
        DistributionChannel::ThirdPartyStore => "第三方应用商店",
        DistributionChannel::DirectApk => "GitHub Release",
    }
}

pub fn update_source_url_for(
    channel: DistributionChannel,
    store_url: &str,
    release_url: Option<&str>,
) -> String {
    match channel {
        DistributionChannel::GooglePlay => {
            if store_url.starts_with("https://") {
                store_url.to_string()
            } else {
                PLAY_STORE_URL.to_string()
            }
        }
        DistributionChannel::ThirdPartyStore => {
            if store_url.starts_with("https://") {
                store_url.to_string()
            } else {
                release_url
                    .filter(|url| url.starts_with("https://"))
                    .unwrap_or(APP_RELEASES_URL)
                    .to_string()
            }
        }
        DistributionChannel::DirectApk => release_url
            .filter(|url| url.starts_with("https://"))
            .unwrap_or(APP_RELEASES_URL)
            .to_string(),
    }
}

pub fn update_source_url(release_url: Option<&str>) -> String {
    update_source_url_for(
        current_distribution_channel(),
        current_store_url(),
        release_url,
    )
}

/// Pick the release asset for this platform. Manual-only platforms return
/// None because the UI falls back to the release page.
pub fn select_release_asset(
    release: &ReleaseInfo,
    platform: UpdatePlatform,
) -> Option<&ReleaseAsset> {
    let suffix = match platform {
        UpdatePlatform::WindowsX64 => "-windows-x64-setup.exe",
        UpdatePlatform::AndroidArm64 => "-android-arm64.apk",
        UpdatePlatform::Linux | UpdatePlatform::Other => return None,
    };
    release
        .assets
        .iter()
        .find(|asset| asset.name.ends_with(suffix) && asset.name.starts_with("Sulafat-"))
}

pub fn release_page_url(release: &ReleaseInfo) -> String {
    if release.html_url.starts_with("https://") {
        release.html_url.clone()
    } else {
        APP_RELEASES_URL.to_string()
    }
}

fn request_headers(user_agent: &str) -> BTreeMap<String, String> {
    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), user_agent.to_string());
    headers.insert(
        "accept".to_string(),
        "application/vnd.github+json".to_string(),
    );
    headers
}

/// Fetch the release list and return the newest release with notes and assets.
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let allow: Vec<String> = UPDATE_API_HOSTS
        .iter()
        .map(|host| host.to_string())
        .collect();
    let (status, body) = lilt_lua::app_https_get(
        APP_RELEASES_API,
        &allow,
        request_headers("Sulafat-updater"),
        2 * 1024 * 1024,
    )?;
    if status != 200 {
        return Err(format!("GitHub 返回状态 {status}"));
    }
    let value: serde_json::Value =
        serde_json::from_slice(&body).map_err(|_| "更新响应不是有效 JSON".to_string())?;
    parse_release_info(&value).ok_or_else(|| "没有找到已发布的版本".to_string())
}

fn download_host_allow() -> Vec<String> {
    UPDATE_DOWNLOAD_HOSTS
        .iter()
        .map(|host| host.to_string())
        .collect()
}

/// Parse a `.sha256` sidecar (`<hex>  <name>`).
pub fn parse_sha256_checksum(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(token.to_ascii_lowercase())
}

/// Download the small `.sha256` sidecar published next to a release asset.
pub fn fetch_asset_checksum(asset: &ReleaseAsset) -> Result<String, String> {
    let url = format!("{}.sha256", asset.url);
    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), "Sulafat-updater".to_string());
    let allow = download_host_allow();
    let mut body = Vec::new();
    lilt_lua::app_https_download(&url, &allow, headers, 64 * 1024, &mut |chunk| {
        body.extend_from_slice(chunk);
        Ok(())
    })
    .map_err(|error| format!("读取校验文件失败：{}", update_error_text(&error)))?;
    let text = String::from_utf8_lossy(&body);
    parse_sha256_checksum(&text).ok_or_else(|| "校验文件格式无效".to_string())
}

pub fn update_error_text(error: &str) -> String {
    if error.contains("unavailable on this platform") {
        return "当前平台暂不支持联网请求。".into();
    }
    if error.contains("GitHub 返回状态 403") || error.contains("状态 403") {
        return "GitHub 暂时拒绝访问（可能触发了频率限制），请稍后再试。".into();
    }
    if error.contains("HTTP transport failed")
        || error.contains("DNS resolution")
        || error.contains("Android HTTPS")
        || error.contains("non-public address")
        || error.contains("timed out")
        || error.contains("timeout")
    {
        return "网络连接失败，请检查网络或代理设置后重试。".into();
    }
    error.to_string()
}

/// Release metadata is fetched over the network and later persisted in
/// `state.json`, so both the version and the asset name must be a single
/// harmless path component. Without this check a tag such as
/// `v1.0.0-../../..` or an asset named `../x` could escape `<data>/updates`.
pub fn is_safe_update_segment(text: &str) -> bool {
    const MAX_SEGMENT_BYTES: usize = 128;
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_SEGMENT_BYTES
        && bytes[0] != b'.'
        && bytes[bytes.len() - 1] != b'.'
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
}

pub fn update_download_path(data_dir: &Path, version: &str, asset: &str) -> Option<PathBuf> {
    if !is_safe_update_segment(version) || !is_safe_update_segment(asset) {
        return None;
    }
    Some(data_dir.join("updates").join(version).join(asset))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadedUpdate {
    pub version: String,
    pub asset: String,
    pub path: PathBuf,
    pub sha256: String,
}

/// Download one release asset to `<data>/updates/<version>/<asset>`, verify
/// its SHA-256 and atomically publish it only after the check succeeds.
pub fn download_release_asset(
    release: &ReleaseInfo,
    asset: &ReleaseAsset,
    expected_sha256: &str,
    data_dir: &Path,
) -> Result<DownloadedUpdate, String> {
    let destination = update_download_path(data_dir, &release.version, &asset.name)
        .ok_or_else(|| "更新包文件名不合法，已拒绝下载".to_string())?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建更新目录：{error}"))?;
    }
    let temp = destination.with_file_name(format!("{}.part", asset.name));
    let _ = fs::remove_file(&temp);
    let mut file = fs::File::create(&temp).map_err(|error| format!("无法写入更新文件：{error}"))?;
    let mut hasher = Sha256::new();
    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), "Sulafat-updater".to_string());
    let allow = download_host_allow();
    let result = lilt_lua::app_https_download(
        &asset.url,
        &allow,
        headers,
        MAX_UPDATE_DOWNLOAD_BYTES,
        &mut |chunk| {
            file.write_all(chunk)
                .map_err(|error| format!("写入更新文件失败：{error}"))?;
            hasher.update(chunk);
            Ok(())
        },
    );
    if let Err(error) = result {
        drop(file);
        let _ = fs::remove_file(&temp);
        return Err(format!("下载更新失败：{}", update_error_text(&error)));
    }
    file.sync_all()
        .map_err(|error| format!("刷新更新文件失败：{error}"))?;
    drop(file);
    let digest = format!("{:x}", hasher.finalize());
    if digest != expected_sha256.to_ascii_lowercase() {
        let _ = fs::remove_file(&temp);
        return Err("更新文件校验失败：SHA-256 与发布页不一致".into());
    }
    if fs::rename(&temp, &destination).is_err() {
        let _ = fs::remove_file(&destination);
        fs::rename(&temp, &destination).map_err(|error| format!("无法保存更新文件：{error}"))?;
    }
    Ok(DownloadedUpdate {
        version: release.version.clone(),
        asset: asset.name.clone(),
        path: destination,
        sha256: digest,
    })
}

/// Rehash a downloaded file before handing it to the system installer. SHA-256
/// proves integrity of the download; it is not a publisher signature (Ed25519
/// signing of release metadata is tracked as a follow-up).
pub fn verify_sha256_file(path: &Path, expected_sha256: &str) -> Result<(), String> {
    let mut file = fs::File::open(path).map_err(|error| format!("无法读取更新文件：{error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = std::io::Read::read(&mut file, &mut buffer)
            .map_err(|error| format!("无法读取更新文件：{error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = format!("{:x}", hasher.finalize());
    if expected_sha256.is_empty() || digest != expected_sha256.to_ascii_lowercase() {
        return Err("更新文件校验失败：文件已变化，请重新下载。".into());
    }
    Ok(())
}

/// Launch the downloaded installer/APK after the user confirms installation.
pub fn launch_downloaded_update(path: &Path, expected_sha256: &str) -> Result<(), String> {
    if !path.is_file() {
        return Err("下载的更新文件已不存在，请重新下载。".into());
    }
    verify_sha256_file(path, expected_sha256)?;
    bern::platform::open_path(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_is_auto_check_with_manual_install() {
        let prefs = UpdatePrefs::default();
        assert!(prefs.app_auto_check);
        assert!(!prefs.app_auto_download);
        assert!(prefs.plugin_auto_check);
        assert!(!prefs.plugin_auto_update);
    }

    #[test]
    fn old_state_without_update_prefs_loads_recommended_defaults() {
        let prefs: UpdatePrefs = serde_json::from_str("{}").unwrap();
        assert!(prefs.app_auto_check);
        assert!(!prefs.app_auto_download);
        assert!(prefs.plugin_auto_check);
        assert!(!prefs.plugin_auto_update);
    }

    #[test]
    fn version_comparison_orders_prereleases_numerically() {
        use std::cmp::Ordering;
        assert_eq!(
            compare_versions("0.4.2-beta.10", "0.4.2-beta.2"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            compare_versions("0.4.2", "0.4.2-beta.3"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_versions("0.10.0", "0.9.9"), Some(Ordering::Greater));
        assert_eq!(
            compare_versions("v0.4.2-beta3", "0.4.2-beta3"),
            Some(Ordering::Equal)
        );
        assert_eq!(compare_versions("garbage", "0.4.2"), None);
    }

    #[test]
    fn release_parser_keeps_notes_and_assets_of_the_newest_release() {
        let releases = serde_json::json!([
            {
                "tag_name": "v0.4.2-beta3",
                "draft": false,
                "body": "old notes",
                "html_url": "https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta3",
                "assets": []
            },
            {
                "tag_name": "v0.4.2-beta4",
                "draft": false,
                "body": "## 新版本\n- 更新说明",
                "html_url": "https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta4",
                "assets": [
                    {
                        "name": "Sulafat-0.4.2-beta4-windows-x64-setup.exe",
                        "browser_download_url": "https://github.com/houmu05/sulafat/releases/download/v0.4.2-beta4/Sulafat-0.4.2-beta4-windows-x64-setup.exe",
                        "size": 1234
                    },
                    {
                        "name": "Sulafat-0.4.2-beta4-android-arm64.apk",
                        "browser_download_url": "https://github.com/houmu05/sulafat/releases/download/v0.4.2-beta4/Sulafat-0.4.2-beta4-android-arm64.apk",
                        "size": 4321
                    }
                ]
            },
            { "tag_name": "v9.9.9", "draft": true, "body": "draft" }
        ]);
        let release = parse_release_info(&releases).unwrap();
        assert_eq!(release.version, "0.4.2-beta4");
        assert!(release.notes.contains("更新说明"));
        let windows = select_release_asset(&release, UpdatePlatform::WindowsX64).unwrap();
        assert!(windows.name.ends_with("-windows-x64-setup.exe"));
        let android = select_release_asset(&release, UpdatePlatform::AndroidArm64).unwrap();
        assert!(android.name.ends_with("-android-arm64.apk"));
        assert!(select_release_asset(&release, UpdatePlatform::Linux).is_none());
        assert_eq!(
            pick_latest_release(&releases).as_deref(),
            Some("v0.4.2-beta4")
        );
    }

    #[test]
    fn release_parser_skips_path_traversal_versions_and_asset_names() {
        let releases = serde_json::json!([
            {
                "tag_name": "v9.9.9-../../evil",
                "draft": false,
                "body": "hostile",
                "assets": [{
                    "name": "Sulafat-9.9.9-windows-x64-setup.exe",
                    "browser_download_url": "https://github.com/houmu05/sulafat/releases/download/v9.9.9/Sulafat-9.9.9-windows-x64-setup.exe",
                    "size": 1
                }]
            },
            {
                "tag_name": "v1.0.0",
                "draft": false,
                "body": "stable",
                "assets": [
                    {
                        "name": "../outside.exe",
                        "browser_download_url": "https://github.com/houmu05/sulafat/releases/download/v1.0.0/outside.exe",
                        "size": 1
                    },
                    {
                        "name": "Sulafat-1.0.0-windows-x64-setup.exe",
                        "browser_download_url": "https://github.com/houmu05/sulafat/releases/download/v1.0.0/Sulafat-1.0.0-windows-x64-setup.exe",
                        "size": 1
                    }
                ]
            }
        ]);
        let release = parse_release_info(&releases).unwrap();
        assert_eq!(release.version, "1.0.0");
        assert_eq!(release.assets.len(), 1);
        assert_eq!(
            release.assets[0].name,
            "Sulafat-1.0.0-windows-x64-setup.exe"
        );
    }

    #[test]
    fn update_download_path_rejects_escapes_and_non_ascii_names() {
        let data = Path::new("data");
        for (version, asset) in [
            ("1.0.0", "../outside.exe"),
            ("1.0.0", "..\\outside.exe"),
            ("1.0.0", "sub/asset.exe"),
            ("1.0.0", "C:asset.exe"),
            ("1.0.0", ".hidden"),
            ("1.0.0", "trailing."),
            ("../../evil", "asset.exe"),
            ("..", "asset.exe"),
            ("1.0.0 稳定版", "asset.exe"),
            ("1.0.0", ""),
        ] {
            assert!(
                update_download_path(data, version, asset).is_none(),
                "expected ({version:?}, {asset:?}) to be rejected"
            );
        }
        assert_eq!(
            update_download_path(data, "1.0.0", "Sulafat-1.0.0-windows-x64-setup.exe"),
            Some(
                data.join("updates")
                    .join("1.0.0")
                    .join("Sulafat-1.0.0-windows-x64-setup.exe")
            )
        );
        assert_eq!(
            update_download_path(
                data,
                "0.4.3-beta.2",
                "Sulafat-0.4.3-beta.2-android-arm64.apk"
            ),
            Some(
                data.join("updates")
                    .join("0.4.3-beta.2")
                    .join("Sulafat-0.4.3-beta.2-android-arm64.apk")
            )
        );
    }

    #[test]
    fn checksum_sidecar_parser_accepts_sha256sum_lines_only() {
        let digest = "a".repeat(64);
        assert_eq!(
            parse_sha256_checksum(&format!("{digest}  Sulafat-file.exe\n")).as_deref(),
            Some(digest.as_str())
        );
        assert!(parse_sha256_checksum("not-a-hash").is_none());
        assert!(parse_sha256_checksum(&"a".repeat(63)).is_none());
    }

    #[test]
    fn due_check_is_low_frequency_and_never_checked_is_due() {
        assert!(update_check_due(0, 1000, 100));
        assert!(!update_check_due(950, 1000, 100));
        assert!(update_check_due(800, 1000, 100));
    }

    #[test]
    fn file_hash_verification_rejects_tampered_bytes() {
        let dir = std::env::temp_dir().join(format!("lilt-update-verify-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("payload.bin");
        fs::write(&path, b"abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_sha256_file(&path, expected).is_ok());
        assert!(verify_sha256_file(&path, &"0".repeat(64)).is_err());
        assert!(verify_sha256_file(&path, "").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_automatic_check_is_not_reported_as_up_to_date() {
        assert_eq!(
            initial_app_update_status(false, false, "", false),
            "尚未检查更新。"
        );
        assert_eq!(
            initial_app_update_status(false, false, "0.4.2-beta3", true),
            "已是最新版本。"
        );
        assert_eq!(
            initial_app_update_status(true, true, "0.4.3-beta.1", true),
            "新版本 0.4.3-beta.1 已下载，待安装。"
        );
        assert_eq!(
            initial_app_update_status(false, true, "0.4.3-beta.1", true),
            "发现新版本。"
        );
    }

    #[test]
    fn distribution_channel_maps_to_official_update_source() {
        assert_eq!(
            distribution_channel_from_text("google-play"),
            DistributionChannel::GooglePlay
        );
        assert_eq!(
            distribution_channel_from_text("third-party-store"),
            DistributionChannel::ThirdPartyStore
        );
        assert_eq!(
            distribution_channel_from_text(""),
            DistributionChannel::DirectApk
        );
        assert_eq!(
            update_source_url_for(
                DistributionChannel::GooglePlay,
                "",
                Some("https://github.com/houmu05/sulafat/releases/tag/v1")
            ),
            PLAY_STORE_URL
        );
        assert_eq!(
            update_source_url_for(
                DistributionChannel::GooglePlay,
                "https://play.google.com/store/apps/details?id=dev.lilt.player",
                None
            ),
            "https://play.google.com/store/apps/details?id=dev.lilt.player"
        );
        assert_eq!(
            update_source_url_for(
                DistributionChannel::ThirdPartyStore,
                "",
                Some("https://example.com/release")
            ),
            "https://example.com/release"
        );
        assert_eq!(
            update_source_url_for(
                DistributionChannel::ThirdPartyStore,
                "https://store.example.com/app",
                None
            ),
            "https://store.example.com/app"
        );
        assert_eq!(
            update_source_url_for(
                DistributionChannel::DirectApk,
                "https://ignored.example.com",
                Some("https://github.com/houmu05/sulafat/releases/tag/v1")
            ),
            "https://github.com/houmu05/sulafat/releases/tag/v1"
        );
        assert_eq!(
            update_source_url_for(DistributionChannel::DirectApk, "", None),
            APP_RELEASES_URL
        );
        assert_eq!(
            update_source_label(DistributionChannel::GooglePlay),
            "Google Play"
        );
    }

    #[test]
    fn only_windows_uses_in_app_download_and_installer_handoff() {
        assert!(app_update_download_supported_for(
            UpdatePlatform::WindowsX64
        ));
        assert!(!app_update_download_supported_for(
            UpdatePlatform::AndroidArm64
        ));
        assert!(!app_update_download_supported_for(UpdatePlatform::Linux));
    }

    #[test]
    #[ignore = "requires network access to api.github.com"]
    fn live_fetch_latest_release_smoke() {
        lilt_lua::set_fake_ip_allow_198_18(true);
        match fetch_latest_release() {
            Ok(release) => println!(
                "latest {} (notes {} chars, {} assets)",
                release.version,
                release.notes.chars().count(),
                release.assets.len()
            ),
            Err(error) => panic!("fetch failed: {error}"),
        }
    }

    #[test]
    #[ignore = "requires network access to github.com release downloads"]
    fn live_download_latest_windows_setup_and_verify_sha256() {
        lilt_lua::set_fake_ip_allow_198_18(true);
        let release = fetch_latest_release().expect("fetch latest release");
        let asset = select_release_asset(&release, UpdatePlatform::WindowsX64)
            .expect("windows setup asset");
        let checksum = fetch_asset_checksum(asset).expect("fetch .sha256 sidecar");
        let dir = std::env::temp_dir().join(format!("lilt-update-live-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let downloaded = download_release_asset(&release, asset, &checksum, &dir)
            .expect("download and verify release asset");
        assert!(downloaded.path.is_file());
        assert_eq!(downloaded.sha256, checksum);
        println!(
            "downloaded {} bytes to {}",
            fs::metadata(&downloaded.path).unwrap().len(),
            downloaded.path.display()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
