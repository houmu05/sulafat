//! Versioned storage for installed Lua plugins.
//!
//! Each installed plugin lives in `<plugins>/<id>/`. Store installs are placed
//! under `<plugins>/<id>/versions/<version-dir>/` and the container's `current`
//! pointer is replaced atomically only after the package was downloaded,
//! hash-checked and validated. The previous version stays on disk (`previous`
//! pointer or the legacy flat layout) so a startup failure can roll back.
//! Legacy flat plugin directories keep working unchanged when no `current`
//! pointer exists.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSIONS_DIR: &str = "versions";
pub const CURRENT_POINTER: &str = "current";
pub const PREVIOUS_POINTER: &str = "previous";
/// Marker for the old flat layout (a published version directory is named
/// `legacy`, so the marker must stay distinct).
pub const LEGACY_POINTER: &str = "legacy-flat";

fn nonce_text() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos:x}", std::process::id())
}

/// A pointer or version directory name must be one safe path component.
pub fn safe_version_entry(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

pub fn sanitize_version(version: &str) -> String {
    let mut out = String::new();
    for ch in version.trim().chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | '+') {
            out.push(ch);
        } else {
            out.push('_');
        }
        if out.len() >= 96 {
            break;
        }
    }
    if out.is_empty() || out == "." || out == ".." {
        out = "version".into();
    }
    out
}

pub fn read_pointer(container: &Path, file: &str) -> Option<String> {
    let text = fs::read_to_string(container.join(file)).ok()?;
    let name = text.trim();
    safe_version_entry(name).then(|| name.to_string())
}

/// Atomically replace (or remove) one pointer file.
pub fn set_pointer(container: &Path, file: &str, value: Option<&str>) -> Result<(), String> {
    let target = container.join(file);
    match value {
        Some(value) => {
            if !safe_version_entry(value) {
                return Err(format!("非法版本目录名：{value}"));
            }
            fs::create_dir_all(container).map_err(|error| format!("无法创建插件目录：{error}"))?;
            let temp = container.join(format!(".{file}.tmp-{}", nonce_text()));
            fs::write(&temp, format!("{value}\n"))
                .map_err(|error| format!("无法写入版本指针：{error}"))?;
            if let Err(error) = crate::stream_cache::atomic_replace(&temp, &target) {
                let _ = fs::remove_file(&temp);
                return Err(format!("无法切换版本指针：{error}"));
            }
            Ok(())
        }
        None => match fs::remove_file(&target) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("无法清除版本指针：{error}")),
        },
    }
}

/// The active package directory for a plugin container: the version selected
/// by `current` when it is intact, otherwise the legacy flat directory.
pub fn active_plugin_dir(container: &Path) -> Option<PathBuf> {
    if let Some(name) = read_pointer(container, CURRENT_POINTER) {
        let dir = container.join(VERSIONS_DIR).join(&name);
        if dir.join("manifest.json").is_file() {
            return Some(dir);
        }
    }
    if container.join("manifest.json").is_file() {
        return Some(container.to_path_buf());
    }
    // After a failed switch or rollback, the previous version directory is a
    // safe fallback before declaring the container unusable.
    if let Some((_, dir)) = previous_plugin_dir(container) {
        return Some(dir);
    }
    None
}

/// The retained previous version, if its directory is still complete.
pub fn previous_plugin_dir(container: &Path) -> Option<(String, PathBuf)> {
    let name = read_pointer(container, PREVIOUS_POINTER)?;
    if name == LEGACY_POINTER {
        if container.join("manifest.json").is_file() {
            return Some((LEGACY_POINTER.to_string(), container.to_path_buf()));
        }
        return None;
    }
    let dir = container.join(VERSIONS_DIR).join(&name);
    if dir.join("manifest.json").is_file() {
        Some((name, dir))
    } else {
        None
    }
}

/// Allocate a unused version directory name (`<version>` first, then a
/// suffixed one when the same version is reinstalled without overwriting the
/// retained copy).
pub fn allocate_version_dir_name(container: &Path, version: &str) -> String {
    let base = sanitize_version(version);
    let versions = container.join(VERSIONS_DIR);
    if !versions.join(&base).exists() {
        return base;
    }
    for attempt in 0..32 {
        let candidate = format!("{base}-{}", nonce_text());
        let candidate = if attempt == 0 {
            candidate
        } else {
            format!("{candidate}-{attempt}")
        };
        if !versions.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base}-{}", nonce_text())
}

/// Atomically switch `current` to an already validated version directory and
/// remember the previously active one for rollback. The previous version
/// directory is never modified or deleted.
pub fn activate_version(container: &Path, version_dir_name: &str) -> Result<(), String> {
    if !safe_version_entry(version_dir_name) {
        return Err(format!("非法版本目录名：{version_dir_name}"));
    }
    let new_dir = container.join(VERSIONS_DIR).join(version_dir_name);
    if !new_dir.join("manifest.json").is_file() {
        return Err("新版本目录缺少 manifest.json".into());
    }
    let mut previous = read_pointer(container, CURRENT_POINTER);
    if previous.is_none() {
        // A legacy flat plugin cannot stay at the container root once
        // `versions/` and pointer files exist there: package validation would
        // see them as unknown files. Move the legacy files into a version
        // directory first so rolling back still yields a valid package.
        previous = migrate_legacy_to_versions(container)?;
    }
    if let Some(previous) = previous {
        set_pointer(container, PREVIOUS_POINTER, Some(&previous))?;
    } else {
        set_pointer(container, PREVIOUS_POINTER, None)?;
    }
    set_pointer(container, CURRENT_POINTER, Some(version_dir_name))
}

fn move_container_entries(container: &Path, target: &Path) -> Result<(), String> {
    fs::create_dir_all(target).map_err(|error| format!("无法创建版本目录：{error}"))?;
    let entries = fs::read_dir(container).map_err(|error| format!("无法读取插件目录：{error}"))?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        if name_text == VERSIONS_DIR
            || name_text == CURRENT_POINTER
            || name_text == PREVIOUS_POINTER
        {
            continue;
        }
        let from = entry.path();
        let to = target.join(&name);
        if let Err(error) = fs::rename(&from, &to) {
            for (from, to) in moved.iter().rev() {
                let _ = fs::rename(to, from);
            }
            return Err(format!("无法迁移旧版插件文件：{error}"));
        }
        moved.push((from, to));
    }
    Ok(())
}

/// Preserve a legacy flat plugin under `versions/` before the first versioned
/// install. Returns the new version directory name, or None when the container
/// is already versioned or has no legacy manifest.
fn migrate_legacy_to_versions(container: &Path) -> Result<Option<String>, String> {
    if read_pointer(container, CURRENT_POINTER).is_some()
        || !container.join("manifest.json").is_file()
    {
        return Ok(None);
    }
    let versions = container.join(VERSIONS_DIR);
    fs::create_dir_all(&versions).map_err(|error| format!("无法创建版本目录：{error}"))?;
    let name = allocate_version_dir_name(container, "legacy");
    let staging = versions.join(format!(".migrate-{}", nonce_text()));
    move_container_entries(container, &staging)?;
    let final_dir = versions.join(&name);
    if let Err(error) = fs::rename(&staging, &final_dir) {
        let _ = move_container_entries(&staging, container);
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("无法保存旧版插件目录：{error}"));
    }
    Ok(Some(name))
}

/// Roll back to the previous retained version after the active version fails
/// to load at startup. Returns the version directory name and path that should
/// be retried, or None when no usable previous version exists.
pub fn rollback_to_previous(container: &Path) -> Option<(String, PathBuf)> {
    let (previous_name, previous_dir) = previous_plugin_dir(container)?;
    let failed = read_pointer(container, CURRENT_POINTER);
    if previous_name == LEGACY_POINTER {
        set_pointer(container, CURRENT_POINTER, None).ok()?;
    } else {
        set_pointer(container, CURRENT_POINTER, Some(&previous_name)).ok()?;
    }
    if let Some(failed) = failed {
        let _ = set_pointer(container, PREVIOUS_POINTER, Some(&failed));
    } else {
        let _ = set_pointer(container, PREVIOUS_POINTER, None);
    }
    Some((previous_name, previous_dir))
}

/// Move a fully downloaded and validated staging directory into the plugin's
/// version store, then switch the active pointer atomically. A failure before
/// the pointer switch leaves the existing version untouched.
pub fn publish_staged_version(
    container: &Path,
    version: &str,
    staging_dir: &Path,
) -> Result<String, String> {
    let versions = container.join(VERSIONS_DIR);
    fs::create_dir_all(&versions).map_err(|error| format!("无法创建版本目录：{error}"))?;
    let name = allocate_version_dir_name(container, version);
    let final_dir = versions.join(&name);
    fs::rename(staging_dir, &final_dir).map_err(|error| format!("无法写入版本目录：{error}"))?;
    activate_version(container, &name)?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_plugin(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "lilt-plugin-versions-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_manifest(dir: &Path, version: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            format!("{{ \"id\": \"test.plugin\", \"version\": \"{version}\" }}"),
        )
        .unwrap();
    }

    #[test]
    fn pointer_switch_keeps_previous_version_and_rolls_back() {
        let container = temp_plugin("rollback");
        let v1 = container.join("versions").join("1.0.0");
        write_manifest(&v1, "1.0.0");
        set_pointer(&container, CURRENT_POINTER, Some("1.0.0")).unwrap();
        assert_eq!(active_plugin_dir(&container).unwrap(), v1);

        let v2 = container.join("versions").join("2.0.0");
        write_manifest(&v2, "2.0.0");
        activate_version(&container, "2.0.0").unwrap();
        assert_eq!(active_plugin_dir(&container).unwrap(), v2);
        assert_eq!(previous_plugin_dir(&container).unwrap().0, "1.0.0");
        assert!(
            v1.join("manifest.json").is_file(),
            "old version stays on disk"
        );

        let (name, dir) = rollback_to_previous(&container).unwrap();
        assert_eq!(name, "1.0.0");
        assert_eq!(dir, v1);
        assert_eq!(active_plugin_dir(&container).unwrap(), v1);
        assert!(
            v2.join("manifest.json").is_file(),
            "failed version is retained"
        );
        let _ = fs::remove_dir_all(&container);
    }

    #[test]
    fn legacy_flat_plugin_is_migrated_and_restored_on_rollback() {
        let container = temp_plugin("legacy");
        write_manifest(&container, "1.0.0");
        let v2 = container.join("versions").join("2.0.0");
        write_manifest(&v2, "2.0.0");
        activate_version(&container, "2.0.0").unwrap();
        assert_eq!(active_plugin_dir(&container).unwrap(), v2);
        // The legacy files left the container root, so the old package is
        // still a valid directory after rollback.
        assert!(!container.join("manifest.json").exists());
        let (legacy_name, legacy_dir) = previous_plugin_dir(&container).unwrap();
        assert!(legacy_name.starts_with("legacy"));
        assert!(legacy_dir.join("manifest.json").is_file());

        let (name, dir) = rollback_to_previous(&container).unwrap();
        assert_eq!(name, legacy_name);
        assert_eq!(dir, legacy_dir);
        assert_eq!(active_plugin_dir(&container).unwrap(), legacy_dir);
        let manifest = fs::read_to_string(legacy_dir.join("manifest.json")).unwrap();
        assert!(manifest.contains("1.0.0"));
        let _ = fs::remove_dir_all(&container);
    }

    #[test]
    fn failed_publication_leaves_active_pointer_unchanged() {
        let container = temp_plugin("failed");
        let v1 = container.join("versions").join("1.0.0");
        write_manifest(&v1, "1.0.0");
        set_pointer(&container, CURRENT_POINTER, Some("1.0.0")).unwrap();
        let staging = container.join("versions").join(".staging");
        write_manifest(&staging, "2.0.0");
        // Simulate a failure before the staging directory was renamed by
        // removing it; publishing must fail without touching the pointer.
        fs::remove_dir_all(&staging).unwrap();
        assert!(publish_staged_version(&container, "2.0.0", &staging).is_err());
        assert_eq!(active_plugin_dir(&container).unwrap(), v1);
        let _ = fs::remove_dir_all(&container);
    }

    #[test]
    fn same_version_reinstall_gets_a_fresh_directory() {
        let container = temp_plugin("reinstall");
        let v1 = container.join("versions").join("1.0.0");
        write_manifest(&v1, "1.0.0");
        let name = allocate_version_dir_name(&container, "1.0.0");
        assert_ne!(name, "1.0.0");
        assert!(safe_version_entry(&name));
        let _ = fs::remove_dir_all(&container);
    }
}
