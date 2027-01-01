//! Cargo launcher used while Bern builds the Windows application.
//!
//! `bern build` regenerates `target/bern/windows/app/runtime/bern_ui_widgets.inl`
//! from its embedded templates on every run and then invokes `cargo` for the
//! generated glue before MSBuild compiles the C++ application. This shim applies
//! `scripts/patch-winui-runtime.py` at that moment so the following C++ step
//! compiles rounded flyout/menu presenters. It forwards every other cargo call
//! unchanged. Set `LILT_REAL_CARGO` to the real cargo executable, or leave it
//! unset to use the first `cargo.exe` on PATH outside this shim's directory.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(app) = generated_windows_app(&args) {
        if let Err(error) = patch_runtime(&app) {
            eprintln!("lilt cargo shim: {error}");
            return ExitCode::from(1);
        }
    }
    let Some(real) = real_cargo() else {
        eprintln!("lilt cargo shim: could not locate the real cargo; set LILT_REAL_CARGO");
        return ExitCode::from(1);
    };
    match Command::new(&real).args(&args).status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("lilt cargo shim: failed to run {}: {error}", real.display());
            ExitCode::from(1)
        }
    }
}

fn manifest_from_args(args: &[String]) -> Option<PathBuf> {
    let mut iter = args.iter();
    let mut manifest = None;
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--manifest-path=") {
            manifest = Some(PathBuf::from(value));
        } else if arg == "--manifest-path" {
            manifest = iter.next().map(PathBuf::from);
        }
    }
    manifest
}

fn generated_windows_app(args: &[String]) -> Option<PathBuf> {
    let manifest = manifest_from_args(args)?;
    let normalized = manifest.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if !normalized.ends_with("target/bern/windows/glue/cargo.toml") {
        return None;
    }
    let app = manifest.parent()?.parent()?.join("app");
    app.join("runtime/bern_ui_widgets.inl").is_file().then_some(app)
}

fn patch_runtime(app: &Path) -> Result<(), String> {
    let script = repo_root()?.join("scripts/patch-winui-runtime.py");
    if !script.is_file() {
        return Err(format!("patch script not found: {}", script.display()));
    }
    // Resolve interpreters through PATH explicitly: App Execution Alias entries
    // in the WindowsApps directory are not always found by a bare CreateProcess.
    let mut candidates: Vec<(PathBuf, Vec<&str>)> = Vec::new();
    for (name, prefix) in [
        ("python.exe", Vec::new()),
        ("python3.exe", Vec::new()),
        ("py.exe", vec!["-3"]),
    ] {
        if let Some(found) = find_on_path(name) {
            candidates.push((found, prefix));
        }
    }
    if candidates.is_empty() {
        candidates.push((PathBuf::from("python"), Vec::new()));
    }
    let mut last_error = String::new();
    for (program, prefix) in candidates {
        let mut command = Command::new(&program);
        command.args(&prefix).arg(&script).arg(app);
        match command.status() {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => {
                return Err(format!("{} exited with {status}", script.display()));
            }
            Err(error) => last_error = format!("{}: {error}", program.display()),
        }
    }
    Err(format!("could not run the WinUI runtime patch script ({last_error})"))
}

/// PATH entries on Windows can carry stray quotes (some installers write
/// them); a quoted entry then swallows every later entry when split, hiding
/// executables such as the Store Python aliases. Strip quotes before splitting.
fn path_dirs() -> Vec<PathBuf> {
    env::var_os("PATH")
        .map(|paths| paths.to_string_lossy().replace('"', ""))
        .map(|paths| env::split_paths(&paths).collect())
        .unwrap_or_default()
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    path_dirs()
        .into_iter()
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn repo_root() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|error| format!("current_exe: {error}"))?;
    for ancestor in exe.ancestors() {
        if ancestor.join("scripts/patch-winui-runtime.py").is_file() {
            return Ok(ancestor.to_path_buf());
        }
    }
    Err("repository root not found above the cargo shim".into())
}

fn real_cargo() -> Option<PathBuf> {
    if let Some(value) = env::var_os("LILT_REAL_CARGO").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(value));
    }
    let own = env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf));
    path_dirs().into_iter().find_map(|dir| {
        let candidate = dir.join("cargo.exe");
        (candidate.is_file() && own.as_deref() != Some(dir.as_path())).then_some(candidate)
    })
}
