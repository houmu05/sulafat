//! Package-directory loading for local Lilt plugins.
//!
//! `load_dir` walks a directory without following symlinks, enforces Lazer's
//! package limits and allowed file types, and keeps all Lua modules and text
//! resources in memory. No path from a manifest or from Lua is ever joined
//! onto the host filesystem after this point.

use crate::manifest::{is_safe_relative_path, validate_manifest};
use crate::{Manifest, PluginError};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const MAX_FILES: usize = 256;
pub(crate) const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub(crate) const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) const MAX_PATH_CHARS: usize = 200;

const ALLOWED_TEXT_EXTENSIONS: &[&str] = &["json", "md", "txt", "html", "css", "js", "svg", "lua"];

struct FoundFile {
    rel: String,
    path: PathBuf,
}

/// A validated plugin package loaded into memory.
///
/// `manifest` is public for the host plugin list. Lua module and resource
/// maps are private: the only way to inspect them from Lua is through
/// `require` and `host.resource`, and the entry module is never require-able.
#[derive(Clone, Debug)]
pub struct PluginSource {
    /// The validated manifest (the only package metadata exposed publicly).
    pub manifest: Manifest,
    pub(crate) entry_source: String,
    /// Dotted module name (`lib.util`) to UTF-8 source.
    pub(crate) modules: BTreeMap<String, String>,
    /// Safe relative resource path to UTF-8 text (never `.lua` modules).
    pub(crate) resources: BTreeMap<String, String>,
}

impl PluginSource {
    /// Load and validate a plugin directory.
    ///
    /// Accepted files are `manifest.json` anywhere as JSON, a root `LICENSE`,
    /// `*.lua`, and `.json/.md/.txt/.html/.css/.js/.svg` text resources.
    /// `__MACOSX/`, `.DS_Store` and `Thumbs.db` are ignored. Limits are 256
    /// files, 2 MiB per file, 8 MiB total and 200 characters per path.
    /// Symbolic links (and other non-regular entries) reject the package.
    /// The entry file must exist with exactly the manifest's spelling.
    pub fn load_dir(root: &Path) -> Result<Self, PluginError> {
        let canonical_root = fs::canonicalize(root).map_err(|error| {
            PluginError::Manifest(format!(
                "cannot resolve plugin directory `{}`: {error}",
                root.display()
            ))
        })?;
        let mut files = Vec::new();
        let mut seen_lower = HashSet::new();
        let mut seen_dirs = HashSet::from([canonical_root.clone()]);
        let mut total_bytes = 0u64;
        collect_files(
            root,
            &canonical_root,
            "",
            &mut files,
            &mut seen_lower,
            &mut seen_dirs,
            &mut total_bytes,
        )?;

        let manifest_file = files
            .iter()
            .find(|file| file.rel == "manifest.json")
            .ok_or_else(|| PluginError::Manifest("missing manifest.json at plugin root".into()))?;
        let manifest_text = read_text(manifest_file).map_err(|error| {
            PluginError::Manifest(format!("cannot read manifest.json: {error}"))
        })?;
        let manifest: Manifest = serde_json::from_str(&manifest_text)
            .map_err(|error| PluginError::Manifest(format!("invalid manifest.json: {error}")))?;
        validate_manifest(&manifest)?;

        if !files.iter().any(|file| file.rel == manifest.entry) {
            return Err(PluginError::Entry(format!(
                "entry file `{}` is missing from the package (paths are case-sensitive)",
                manifest.entry
            )));
        }

        let mut entry_source = None;
        let mut modules: BTreeMap<String, String> = BTreeMap::new();
        let mut resources: BTreeMap<String, String> = BTreeMap::new();
        for file in &files {
            let text = read_text(file)?;
            if file.rel.to_ascii_lowercase().ends_with(".lua") {
                if file.rel == manifest.entry {
                    entry_source = Some(text);
                } else {
                    let stem = &file.rel[..file.rel.len() - 4];
                    let module_name = stem.replace('/', ".");
                    if modules.insert(module_name.clone(), text).is_some() {
                        return Err(PluginError::Entry(format!(
                            "Lua module name `{module_name}` is produced by more than one file"
                        )));
                    }
                }
            } else {
                resources.insert(file.rel.clone(), text);
            }
        }
        let entry_source = entry_source.ok_or_else(|| {
            PluginError::Entry(format!("entry file `{}` was not loaded", manifest.entry))
        })?;

        Ok(Self {
            manifest,
            entry_source,
            modules,
            resources,
        })
    }

    /// Build a single-file, in-memory plugin without package I/O.
    ///
    /// This is useful for embedders and tests that already hold trusted Lua
    /// source. It validates the manifest and entry path, but has no modules or
    /// resources beyond the entry source.
    pub fn from_lua(
        manifest: Manifest,
        entry_source: impl Into<String>,
    ) -> Result<Self, PluginError> {
        validate_manifest(&manifest)?;
        let entry_source = entry_source.into();
        if entry_source.len() as u64 > MAX_FILE_BYTES {
            return Err(PluginError::Entry(
                "entry source exceeds the 2 MiB single-file limit".into(),
            ));
        }
        Ok(Self {
            manifest,
            entry_source,
            modules: BTreeMap::new(),
            resources: BTreeMap::new(),
        })
    }
}

fn ignored_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("__MACOSX")
        || name.eq_ignore_ascii_case(".DS_Store")
        || name.eq_ignore_ascii_case("Thumbs.db")
}

fn allowed_extension(rel: &str) -> bool {
    if rel == "LICENSE" {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    ALLOWED_TEXT_EXTENSIONS
        .iter()
        .any(|allowed| extension.eq_ignore_ascii_case(allowed))
}

fn collect_files(
    dir: &Path,
    canonical_root: &Path,
    prefix: &str,
    files: &mut Vec<FoundFile>,
    seen_lower: &mut HashSet<String>,
    seen_dirs: &mut HashSet<PathBuf>,
    total_bytes: &mut u64,
) -> Result<(), PluginError> {
    let entries = fs::read_dir(dir).map_err(|error| {
        if prefix.is_empty() {
            PluginError::Manifest(format!("cannot read plugin directory: {error}"))
        } else {
            PluginError::Entry(format!("cannot read directory `{prefix}`: {error}"))
        }
    })?;
    for entry in entries {
        let entry =
            entry.map_err(|error| PluginError::Entry(format!("cannot walk package: {error}")))?;
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            return Err(PluginError::Entry(
                "package contains a non-UTF-8 file name".into(),
            ));
        };
        if ignored_name(name) {
            continue;
        }
        let name = name.to_owned();
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
            PluginError::Entry(format!("cannot inspect package entry `{rel}`: {error}"))
        })?;
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            return Err(PluginError::Entry(format!(
                "symbolic links are not allowed in a plugin package: `{rel}`"
            )));
        }
        // Resolve links/junctions too: a directory reparse point that the
        // platform does not report as a symlink must not escape the package.
        let canonical = fs::canonicalize(entry.path()).map_err(|error| {
            PluginError::Entry(format!("cannot resolve package entry `{rel}`: {error}"))
        })?;
        if !canonical.starts_with(canonical_root) {
            return Err(PluginError::Entry(format!(
                "package entry escapes the plugin directory: `{rel}`"
            )));
        }
        if file_type.is_dir() {
            if !seen_dirs.insert(canonical.clone()) {
                return Err(PluginError::Entry(format!(
                    "package directory cycle or duplicate reached through a link: `{rel}`"
                )));
            }
            collect_files(
                &entry.path(),
                canonical_root,
                &rel,
                files,
                seen_lower,
                seen_dirs,
                total_bytes,
            )?;
            continue;
        }
        if !file_type.is_file() {
            return Err(PluginError::Entry(format!(
                "unsupported filesystem entry in plugin package: `{rel}`"
            )));
        }
        if rel.chars().count() > MAX_PATH_CHARS {
            return Err(PluginError::Entry(format!(
                "package path exceeds {MAX_PATH_CHARS} characters: `{rel}`"
            )));
        }
        if !is_safe_relative_path(&rel) {
            return Err(PluginError::Entry(format!("unsafe package path: `{rel}`")));
        }
        if !allowed_extension(&rel) {
            return Err(PluginError::Entry(format!(
                "file type is not allowed in a plugin package: `{rel}`"
            )));
        }
        if files.len() >= MAX_FILES {
            return Err(PluginError::Entry(format!(
                "plugin package contains more than {MAX_FILES} files"
            )));
        }
        let lower = rel.to_lowercase();
        if !seen_lower.insert(lower) {
            return Err(PluginError::Entry(format!(
                "duplicate package path (case-insensitive): `{rel}`"
            )));
        }
        let size = metadata.len();
        if size > MAX_FILE_BYTES {
            return Err(PluginError::Entry(format!(
                "file `{rel}` exceeds the 2 MiB single-file limit"
            )));
        }
        *total_bytes = total_bytes.saturating_add(size);
        if *total_bytes > MAX_TOTAL_BYTES {
            return Err(PluginError::Entry(
                "plugin package exceeds the 8 MiB total size limit".into(),
            ));
        }
        files.push(FoundFile {
            rel,
            path: entry.path(),
        });
    }
    Ok(())
}

fn read_text(file: &FoundFile) -> Result<String, PluginError> {
    let bytes = fs::read(&file.path).map_err(|error| {
        PluginError::Entry(format!("cannot read package file `{}`: {error}", file.rel))
    })?;
    String::from_utf8(bytes).map_err(|_| {
        PluginError::Entry(format!(
            "package file `{}` is not valid UTF-8 text",
            file.rel
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, manifest};
    use std::fs;

    fn manifest_json(entry: &str) -> String {
        serde_json::json!({
            "id": "org.example.package",
            "name": "Package Fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "type": "gateway",
            "provider": "package_fixture",
            "entry": entry,
            "permissions": {"network": [], "media": [], "storage": false}
        })
        .to_string()
    }

    fn write_minimal(dir: &TempDir, entry: &str) {
        dir.write("manifest.json", manifest_json(entry));
        dir.write(entry, "return { call = function() return true end }\n");
    }

    #[test]
    fn load_dir_loads_modules_resources_and_ignores_junk() {
        let dir = TempDir::new("pkg-ok");
        write_minimal(&dir, "main.lua");
        dir.write("lib/util.lua", "return { answer = 42 }\n");
        dir.write("data/keys.json", "{\"k\":1}\n");
        dir.write("README.md", "# hi\n");
        dir.write("frontend/index.html", "<p>hi</p>\n");
        dir.write("LICENSE", "license text\n");
        dir.write(".DS_Store", "junk");
        dir.write("Thumbs.db", "junk");
        dir.write("__MACOSX/._main.lua", "junk");
        let source = PluginSource::load_dir(dir.path()).unwrap();
        assert_eq!(source.manifest.id, "org.example.package");
        assert!(source.entry_source.contains("return true"));
        assert_eq!(source.modules.len(), 1);
        assert_eq!(source.modules["lib.util"], "return { answer = 42 }\n");
        assert_eq!(source.resources["data/keys.json"], "{\"k\":1}\n");
        assert_eq!(source.resources["LICENSE"], "license text\n");
        assert!(source.resources.contains_key("manifest.json"));
        assert!(
            !source.modules.contains_key("main"),
            "entry is not a module"
        );
        assert!(!source.modules.contains_key("data.keys"));
    }

    #[test]
    fn load_dir_rejects_bad_extensions_entries_and_manifests() {
        let dir = TempDir::new("pkg-ext");
        write_minimal(&dir, "main.lua");
        dir.write("image.png", "not allowed");
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");
        assert!(error.to_string().contains("file type"));

        let dir = TempDir::new("pkg-missing-entry");
        write_minimal(&dir, "main.lua");
        fs::remove_file(dir.path().join("main.lua")).unwrap();
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");

        let dir = TempDir::new("pkg-missing-manifest");
        dir.write("main.lua", "return { call = function() end }\n");
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Manifest(_)), "{error}");

        let dir = TempDir::new("pkg-bad-manifest");
        dir.write("manifest.json", "{not json");
        dir.write("main.lua", "return { call = function() end }\n");
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Manifest(_)), "{error}");

        let dir = TempDir::new("pkg-missing-api");
        dir.write(
            "manifest.json",
            "{\"id\":\"org.example.noapi\",\"name\":\"No API\",\"version\":\"1.0.0\",\"provider\":\"x\"}",
        );
        dir.write("main.lua", "return { call = function() end }\n");
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Manifest(_)), "{error}");
    }

    #[test]
    fn load_dir_rejects_unsafe_path_components_and_extra_files() {
        // Pure path policy covers traversal shapes that cannot exist on disk.
        for bad in [
            "../escape.lua",
            "./main.lua",
            "a/../b.lua",
            "a/./b.lua",
            "a//b.lua",
            "/absolute.lua",
            "C:/drive.lua",
            "a\\b.lua",
            "a/bad?.lua",
            "a/bad*.lua",
            "a/bad<.lua",
            "a/trailing./x.lua",
            "a/trailing /x.lua",
            "a/control\u{7}.lua",
        ] {
            assert!(!is_safe_relative_path(bad), "should reject {bad:?}");
        }
        assert!(!is_safe_relative_path(&"a".repeat(201)));
        assert!(is_safe_relative_path("a/b.lua"));

        let dir = TempDir::new("pkg-bad-name");
        write_minimal(&dir, "main.lua");
        dir.write("bad:name.lua", "return true\n");
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");
    }

    #[test]
    fn load_dir_enforces_file_count_and_size_limits() {
        let dir = TempDir::new("pkg-count");
        write_minimal(&dir, "main.lua");
        for i in 0..255 {
            dir.write(&format!("res/f{i}.txt"), "x");
        }
        assert!(PluginSource::load_dir(dir.path()).is_err());

        let dir = TempDir::new("pkg-single");
        write_minimal(&dir, "main.lua");
        dir.write("big.txt", vec![b'x'; MAX_FILE_BYTES as usize + 1]);
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");

        let dir = TempDir::new("pkg-total");
        write_minimal(&dir, "main.lua");
        // Five files of 1.7 MiB: each is below 2 MiB, total is above 8 MiB.
        let chunk = vec![b'y'; 1_700_000];
        for i in 0..5 {
            dir.write(&format!("chunk{i}.txt"), &chunk);
        }
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");
        assert!(error.to_string().contains("8 MiB"));
    }

    #[test]
    fn ignored_junk_does_not_count_towards_limits() {
        let dir = TempDir::new("pkg-junk-limit");
        write_minimal(&dir, "main.lua");
        for i in 0..300 {
            dir.write(&format!("__MACOSX/.DS_Store{i}"), "junk");
            dir.write(".DS_Store", "junk");
        }
        // __MACOSX is an ignored subtree, so the 300 junk entries are skipped.
        assert!(PluginSource::load_dir(dir.path()).is_ok());
    }

    #[test]
    fn load_dir_rejects_symbolic_link_entries() {
        let outside = TempDir::new("pkg-outside");
        outside.write("secret.txt", "not part of the plugin");
        let dir = TempDir::new("pkg-symlink");
        write_minimal(&dir, "main.lua");
        let link = dir.path().join("link.txt");
        let target = outside.path().join("secret.txt");
        #[cfg(windows)]
        let created = std::os::windows::fs::symlink_file(&target, &link);
        #[cfg(unix)]
        let created = std::os::unix::fs::symlink(&target, &link);
        #[cfg(not(any(windows, unix)))]
        let created: std::io::Result<()> = Err(std::io::Error::other(
            "symlink creation is unsupported on this platform",
        ));
        if created.is_err() {
            // Creating symlinks may require privileges on Windows; the code
            // path is still covered by the explicit symlink_metadata check.
            return;
        }
        let error = PluginSource::load_dir(dir.path()).unwrap_err();
        assert!(matches!(error, PluginError::Entry(_)), "{error}");
        assert!(error.to_string().contains("symbolic links"));
    }

    #[test]
    fn from_lua_validates_manifest_and_allows_no_modules() {
        let mut good = manifest();
        good.provider = Some("fixture".into());
        let source =
            PluginSource::from_lua(good.clone(), "return { call = function() return true end }")
                .unwrap();
        assert_eq!(source.manifest, good);
        assert!(source.modules.is_empty());
        assert!(source.resources.is_empty());
        let mut bad = good;
        bad.api_version = 2;
        assert!(matches!(
            PluginSource::from_lua(bad, "return {}"),
            Err(PluginError::ApiVersion(2))
        ));
    }
}
