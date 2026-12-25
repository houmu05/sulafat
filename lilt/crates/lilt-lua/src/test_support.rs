//! Small test-only helpers. No production code depends on this module.

use crate::manifest::{Manifest, Permissions, PluginKind};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

pub fn manifest() -> Manifest {
    Manifest {
        id: "org.example.fixture".into(),
        name: "Fixture".into(),
        version: "1.0.0".into(),
        api_version: 1,
        entry: "main.lua".into(),
        description: String::new(),
        author: String::new(),
        kind: PluginKind::Gateway,
        provider: Some("fixture".into()),
        capabilities: vec!["search".into()],
        auth: Vec::new(),
        permissions: Permissions::default(),
    }
}

/// A unique, self-cleaning directory under the OS temp directory.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let counter = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "lilt-lua-{prefix}-{}-{counter}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.path.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
