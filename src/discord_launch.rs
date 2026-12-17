#[cfg(windows)]
pub fn register(client_id: &str) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().to_string();
    let wide = |s: &str| -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect() };
    let key = format!(r"Software\Classes\discord-{client_id}");
    let entries = [
        (key.clone(), None, format!("URL:Run game {client_id} protocol")),
        (key.clone(), Some("URL Protocol"), String::new()),
        (format!(r"{key}\DefaultIcon"), None, exe.clone()),
        (format!(r"{key}\shell\open\command"), None, format!("\"{exe}\"")),
    ];
    for (subkey, name, value) in entries {
        let subkey = wide(&subkey);
        let name = name.map(wide);
        let value = wide(&value);
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            );
        }
    }
}

#[cfg(target_os = "linux")]
pub fn register(client_id: &str) {
    let exe = std::env::var("APPIMAGE")
        .ok()
        .filter(|path| !path.is_empty())
        .or_else(|| std::env::current_exe().ok().map(|path| path.to_string_lossy().into_owned()));
    let Some(exe) = exe else { return };
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|dir| !dir.is_empty())
        .or_else(|| std::env::var("HOME").ok().map(|home| format!("{home}/.local/share")));
    let Some(data) = data else { return };
    let dir = std::path::Path::new(&data).join("applications");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let scheme = format!("discord-{client_id}");
    let file = format!("{scheme}.desktop");
    let entry = format!(
        "[Desktop Entry]\nName=Zipto\nExec=\"{}\" %u\nType=Application\nNoDisplay=true\nCategories=Game;\nMimeType=x-scheme-handler/{scheme};\n",
        exe.replace('"', "\\\"")
    );
    if std::fs::write(dir.join(&file), entry).is_err() {
        return;
    }
    let _ = std::process::Command::new("xdg-mime")
        .args(["default", &file, &format!("x-scheme-handler/{scheme}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn register(_client_id: &str) {}
