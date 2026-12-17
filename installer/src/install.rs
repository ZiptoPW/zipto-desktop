use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

const APP_NAME: &str = "Zipto";
const EXE_NAME: &str = "Zipto.exe";
const UNINSTALLER: &str = "uninstall.exe";
const PUBLISHER: &str = "Zipto";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Zipto";
const DISCORD_KEY: &str = r"Software\Classes\discord-1582924140384493570";
const TEMP_PREFIX: &str = "zipto-uninstall-";
const LOCK_RETRIES: u32 = 40;
const LOCK_WAIT: Duration = Duration::from_millis(250);

pub struct Options {
    pub dir: PathBuf,
    pub desktop: bool,
    pub start_menu: bool,
}

impl Options {
    pub fn update() -> Self {
        Self { dir: current_dir(), desktop: false, start_menu: false }
    }
}

#[derive(Clone, Copy)]
pub enum Step {
    Copy,
    Uninstaller,
    Shortcuts,
    Register,
    Remove,
    Unregister,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Copy => "Copying Zipto",
            Step::Uninstaller => "Adding the uninstaller",
            Step::Shortcuts => "Making shortcuts",
            Step::Register => "Adding Zipto to installed apps",
            Step::Remove => "Removing Zipto",
            Step::Unregister => "Removing shortcuts and links",
        }
    }
}

pub fn current_dir() -> PathBuf {
    if let Some(dir) = registry::read(UNINSTALL_KEY, "InstallLocation") {
        let dir = PathBuf::from(dir.trim_matches('"'));
        if dir.is_absolute() {
            return dir;
        }
    }
    let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    base.join("Programs").join(APP_NAME)
}

pub fn installed_version() -> Option<String> {
    registry::read(UNINSTALL_KEY, "DisplayVersion").filter(|v| !v.is_empty())
}

fn retry<T>(mut action: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut attempt = 0;
    loop {
        match action() {
            Ok(value) => return Ok(value),
            Err(error) if attempt + 1 >= LOCK_RETRIES => return Err(error),
            Err(_) => {
                attempt += 1;
                thread::sleep(LOCK_WAIT);
            }
        }
    }
}

fn locked(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => "Zipto is still open. Close it and try again.".into(),
        _ => format!("Could not write the Zipto files: {error}"),
    }
}

pub fn install(bytes: &[u8], version: &str, options: &Options, mut progress: impl FnMut(u32, Step)) -> Result<PathBuf, String> {
    if bytes.is_empty() {
        return Err("This setup was built without the Zipto app inside it.".into());
    }
    let dir = &options.dir;
    let exe = dir.join(EXE_NAME);

    progress(10, Step::Copy);
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the folder {}: {e}", dir.display()))?;
    let staged = dir.join(format!("{EXE_NAME}.new"));
    std::fs::write(&staged, bytes).map_err(locked)?;
    retry(|| std::fs::rename(&staged, &exe)).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        locked(e)
    })?;

    progress(45, Step::Uninstaller);
    let uninstaller = dir.join(UNINSTALLER);
    let me = std::env::current_exe().ok();
    if me.as_deref() != Some(uninstaller.as_path()) {
        if let Some(me) = me {
            let _ = retry(|| std::fs::copy(&me, &uninstaller));
        }
    }

    progress(65, Step::Shortcuts);
    if options.start_menu {
        if let Some(path) = shortcuts::start_menu() {
            shortcuts::create(&exe, &path);
        }
    }
    if options.desktop {
        if let Some(path) = shortcuts::desktop() {
            shortcuts::create(&exe, &path);
        }
    }

    progress(85, Step::Register);
    let size_kb = (bytes.len() as u32 + 1023) / 1024 * 2;
    let quoted_uninstaller = format!("\"{}\"", uninstaller.display());
    registry::write_str(UNINSTALL_KEY, "DisplayName", APP_NAME);
    registry::write_str(UNINSTALL_KEY, "DisplayVersion", version);
    registry::write_str(UNINSTALL_KEY, "Publisher", PUBLISHER);
    registry::write_str(UNINSTALL_KEY, "DisplayIcon", &exe.display().to_string());
    registry::write_str(UNINSTALL_KEY, "InstallLocation", &dir.display().to_string());
    registry::write_str(UNINSTALL_KEY, "UninstallString", &format!("{quoted_uninstaller} /UNINSTALL"));
    registry::write_str(UNINSTALL_KEY, "QuietUninstallString", &format!("{quoted_uninstaller} /UNINSTALL"));
    registry::write_str(UNINSTALL_KEY, "URLInfoAbout", "https://zipto.pw");
    registry::write_dword(UNINSTALL_KEY, "NoModify", 1);
    registry::write_dword(UNINSTALL_KEY, "NoRepair", 1);
    registry::write_dword(UNINSTALL_KEY, "EstimatedSize", size_kb);

    Ok(exe)
}

pub fn uninstall(mut progress: impl FnMut(u32, Step)) -> Result<(), String> {
    let dir = current_dir();

    progress(15, Step::Remove);
    let exe = dir.join(EXE_NAME);
    if exe.exists() {
        retry(|| std::fs::remove_file(&exe)).map_err(locked)?;
    }
    let _ = std::fs::remove_file(dir.join(UNINSTALLER));
    let _ = std::fs::remove_file(dir.join(format!("{EXE_NAME}.new")));
    let _ = std::fs::remove_dir(&dir);

    progress(60, Step::Unregister);
    for path in [shortcuts::start_menu(), shortcuts::desktop()].into_iter().flatten() {
        let _ = std::fs::remove_file(path);
    }
    registry::delete_tree(UNINSTALL_KEY);
    registry::delete_tree(DISCORD_KEY);
    Ok(())
}

pub fn launch(exe: &Path, args: &[String]) {
    let mut command = Command::new(exe);
    command.args(args);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    let _ = command.spawn();
}

pub fn running_from_temp() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().map(|name| name.to_string_lossy().starts_with(TEMP_PREFIX)))
        .unwrap_or(false)
}

pub fn relaunch_from_temp() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let copy = std::env::temp_dir().join(format!("{TEMP_PREFIX}{}.exe", std::process::id()));
    if std::fs::copy(&me, &copy).is_err() {
        return false;
    }
    Command::new(&copy).arg("/UNINSTALL").spawn().is_ok()
}

#[cfg(windows)]
mod shortcuts {
    use std::path::{Path, PathBuf};

    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, SHGetKnownFolderPath};

    fn known(id: &GUID) -> Option<PathBuf> {
        let mut raw = std::ptr::null_mut();
        let ok = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw) };
        if ok != 0 || raw.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| unsafe { *raw.add(i) } != 0).count();
        let path = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
        unsafe { CoTaskMemFree(raw.cast()) };
        Some(PathBuf::from(path))
    }

    pub fn start_menu() -> Option<PathBuf> {
        known(&FOLDERID_Programs).map(|dir| dir.join("Zipto.lnk"))
    }

    pub fn desktop() -> Option<PathBuf> {
        known(&FOLDERID_Desktop).map(|dir| dir.join("Zipto.lnk"))
    }

    pub fn create(target: &Path, at: &Path) {
        let Ok(mut link) = mslnk::ShellLink::new(target) else { return };
        link.set_working_dir(target.parent().map(|dir| dir.display().to_string()));
        link.set_icon_location(Some(target.display().to_string()));
        let _ = link.create_lnk(at);
    }
}

#[cfg(not(windows))]
mod shortcuts {
    use std::path::{Path, PathBuf};

    pub fn start_menu() -> Option<PathBuf> {
        None
    }

    pub fn desktop() -> Option<PathBuf> {
        None
    }

    pub fn create(_target: &Path, _at: &Path) {}
}

#[cfg(windows)]
mod registry {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    pub fn read(key: &str, name: &str) -> Option<String> {
        let key = wide(key);
        let name = wide(name);
        let mut size = 0u32;
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size)
        };
        if status != ERROR_SUCCESS || size == 0 {
            return None;
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    pub fn write_str(key: &str, name: &str, value: &str) {
        let key = wide(key);
        let name = wide(name);
        let value = wide(value);
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), (value.len() * 2) as u32);
        }
    }

    pub fn write_dword(key: &str, name: &str, value: u32) {
        let key = wide(key);
        let name = wide(name);
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_DWORD, (&value as *const u32).cast(), 4);
        }
    }

    pub fn delete_tree(key: &str) {
        let key = wide(key);
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr());
        }
    }
}

#[cfg(not(windows))]
mod registry {
    pub fn read(_key: &str, _name: &str) -> Option<String> {
        None
    }

    pub fn write_str(_key: &str, _name: &str, _value: &str) {}

    pub fn write_dword(_key: &str, _name: &str, _value: u32) {}

    pub fn delete_tree(_key: &str) {}
}
