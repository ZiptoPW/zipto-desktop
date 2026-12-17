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

#[cfg(not(windows))]
pub fn register(_client_id: &str) {}
