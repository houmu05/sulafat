//! Compiles the application version from Bern.toml into the backend so the
//! update module can check releases without trusting a UI-supplied version.
fn main() {
    println!("cargo:rerun-if-changed=../Bern.toml");
    let manifest = std::fs::read_to_string("../Bern.toml").unwrap_or_default();
    let mut version = String::new();
    let mut in_app = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_app = trimmed == "[app]";
            continue;
        }
        if !in_app {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("version") {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let value = rest.trim().trim_matches('"').trim();
                if !value.is_empty() {
                    version = value.to_string();
                }
            }
        }
    }
    if version.is_empty() {
        version = "0.0.0".into();
    }
    println!("cargo:rustc-env=LILT_APP_VERSION={version}");
    println!("cargo:rerun-if-env-changed=LILT_DISTRIBUTION_CHANNEL");
    println!("cargo:rerun-if-env-changed=LILT_ANDROID_STORE_URL");
    let channel = std::env::var("LILT_DISTRIBUTION_CHANNEL").unwrap_or_default();
    let channel = match channel.trim().to_ascii_lowercase().as_str() {
        "google-play" | "googleplay" | "play" => "google-play",
        "third-party-store" | "thirdparty" | "third-party" | "store" => "third-party-store",
        _ => "direct-apk",
    };
    println!("cargo:rustc-env=LILT_DISTRIBUTION_CHANNEL={channel}");
    let store_url = std::env::var("LILT_ANDROID_STORE_URL").unwrap_or_default();
    let store_url = if store_url.trim().starts_with("https://") {
        store_url.trim().to_string()
    } else {
        String::new()
    };
    println!("cargo:rustc-env=LILT_ANDROID_STORE_URL={store_url}");
}
