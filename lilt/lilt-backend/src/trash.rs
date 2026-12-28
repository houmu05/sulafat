//! Move duplicate audio files to the operating system's trash / recycle bin.

use std::path::Path;

pub(crate) fn move_to_trash(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("文件不存在，可能已被移动".into());
    }
    #[cfg(windows)]
    {
        windows_trash(path)
    }
    #[cfg(all(unix, not(target_os = "android")))]
    {
        unix_trash(path)
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("Android 暂不支持将媒体库文件移入系统回收站，请在文件管理器中处理".into())
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        Err("当前平台不支持移入系统回收站".into())
    }
}

#[cfg(windows)]
fn windows_trash(path: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct ShFileOpStructW {
        hwnd: *mut c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut c_void,
        lpsz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(file_op: *mut ShFileOpStructW) -> i32;
    }

    const FO_DELETE: u32 = 0x0003;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide.push(0);
    let mut operation = ShFileOpStructW {
        hwnd: null_mut(),
        w_func: FO_DELETE,
        p_from: wide.as_ptr(),
        p_to: null(),
        f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT,
        f_any_operations_aborted: 0,
        h_name_mappings: null_mut(),
        lpsz_progress_title: null(),
    };
    let code = unsafe { SHFileOperationW(&mut operation) };
    if code == 0 && operation.f_any_operations_aborted == 0 {
        Ok(())
    } else {
        Err(format!("移入回收站失败（错误码 {code}）"))
    }
}

#[cfg(all(unix, not(target_os = "android")))]
fn unix_trash(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;

    let absolute = std::path::absolute(path).map_err(|error| format!("无法解析路径：{error}"))?;
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| std::path::PathBuf::from(home).join(".local/share"))
        })
        .ok_or_else(|| "无法确定用户数据目录".to_string())?;
    let home_trash = data_home.join("Trash");
    match move_into_trash(&home_trash, path, &absolute) {
        Ok(()) => return Ok(()),
        Err(error) if error.raw_os_error() == Some(libc::EXDEV) => {}
        Err(error) => return Err(format!("移入回收站失败：{error}")),
    }

    let metadata =
        std::fs::symlink_metadata(path).map_err(|error| format!("无法读取文件：{error}"))?;
    let device = metadata.dev();
    let parent = absolute
        .parent()
        .ok_or_else(|| "无法确定文件所在目录".to_string())?;
    let mut topdir = parent.to_path_buf();
    for ancestor in parent.ancestors() {
        match std::fs::metadata(ancestor) {
            Ok(info) if info.dev() == device => topdir = ancestor.to_path_buf(),
            _ => break,
        }
    }
    let uid = unsafe { libc::getuid() };
    let shared = topdir.join(".Trash");
    let shared_ok = std::fs::metadata(&shared)
        .map(|info| info.is_dir() && info.mode() & 0o1000 != 0)
        .unwrap_or(false);
    let trash = if shared_ok {
        shared.join(uid.to_string())
    } else {
        topdir.join(format!(".Trash-{uid}"))
    };
    move_into_trash(&trash, path, &absolute).map_err(|error| format!("移入回收站失败：{error}"))
}

#[cfg(all(unix, not(target_os = "android")))]
fn move_into_trash(trash: &Path, source: &Path, original: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::DirBuilderExt;

    let files = trash.join("files");
    let info = trash.join("info");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&files)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&info)?;
    let original_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("file");
    let mut serial = 0u32;
    let name = loop {
        let candidate = if serial == 0 {
            original_name.to_string()
        } else if let Some((stem, extension)) = original_name.rsplit_once('.') {
            format!("{stem}.{serial}.{extension}")
        } else {
            format!("{original_name}.{serial}")
        };
        if !files.join(&candidate).exists() && !info.join(format!("{candidate}.trashinfo")).exists()
        {
            break candidate;
        }
        serial += 1;
    };
    let info_path = info.join(format!("{name}.trashinfo"));
    let encoded = percent_encode_path(&original.to_string_lossy());
    let mut info_file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&info_path)?;
    let body = format!(
        "[Trash Info]\nPath={encoded}\nDeletionDate={}\n",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    );
    if let Err(error) = info_file.write_all(body.as_bytes()) {
        let _ = std::fs::remove_file(&info_path);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(source, files.join(&name)) {
        let _ = std::fs::remove_file(&info_path);
        return Err(error);
    }
    Ok(())
}

#[cfg(any(all(unix, not(target_os = "android")), test))]
fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_info_path_is_percent_encoded() {
        assert_eq!(
            percent_encode_path("/home/seele/Music/歌 (1).flac"),
            "/home/seele/Music/%E6%AD%8C%20%281%29.flac"
        );
    }
}
