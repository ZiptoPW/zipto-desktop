use std::io::Write;
use std::path::PathBuf;

const LOG_NAME: &str = "zipto-crash.log";
const RETRY_ARG: &str = "--zipto-retry=";
const MAX_RETRIES: u32 = 3;
const RETRY_WAIT_MS: u64 = 1500;
const WEBVIEW_BUSY: &str = "0x800700AA";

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

fn retries() -> u32 {
    std::env::args()
        .find_map(|arg| arg.strip_prefix(RETRY_ARG).and_then(|n| n.parse().ok()))
        .unwrap_or(0)
}

pub fn wait_before_retry() {
    let retries = retries();
    if retries > 0 {
        std::thread::sleep(std::time::Duration::from_millis(RETRY_WAIT_MS * u64::from(retries)));
    }
}

fn relaunch(next: u32) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|arg| !arg.starts_with(RETRY_ARG))
        .chain(std::iter::once(format!("{RETRY_ARG}{next}")))
        .collect();
    std::process::Command::new(exe).args(args).spawn().is_ok()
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
        let retries = retries();
        if reason.contains(WEBVIEW_BUSY) && retries < MAX_RETRIES && relaunch(retries + 1) {
            note(&format!("web view busy, starting again (try {})", retries + 1));
            std::process::exit(0);
        }
        report(&format!("Zipto hit an error and has to close: {reason}{place}"));
    }));
}
