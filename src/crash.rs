use std::io::Write;
use std::path::PathBuf;

const LOG_NAME: &str = "zipto-crash.log";

fn log_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_STATE_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Zipto");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(LOG_NAME)
}

fn write_log(message: &str) -> PathBuf {
    let path = log_path();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(
            file,
            "[{stamp}] Zipto {} on {} {}: {message}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
    }
    path
}

#[cfg(windows)]
fn show(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let body = wide(text);
    let title = wide("Zipto could not start");
    unsafe {
        MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn show(text: &str) {
    eprintln!("{text}");
}

pub fn report(message: &str) {
    let path = write_log(message);
    show(&format!(
        "{message}\n\nIf this keeps happening, send this file to Zipto staff in a support ticket:\n{}",
        path.display()
    ));
}

pub fn note(message: &str) {
    write_log(message);
}

pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let reason = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown error".into());
        let place = info
            .location()
            .map(|l| format!(" at {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        report(&format!("Zipto hit an error and has to close: {reason}{place}"));
    }));
}
