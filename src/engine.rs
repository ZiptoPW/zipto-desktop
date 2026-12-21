use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Runtime, Webview, WebviewUrl};

#[cfg(windows)]
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --enable-gpu-rasterization --ignore-gpu-blocklist";

pub fn builder<R: Runtime>(label: impl Into<String>, url: WebviewUrl) -> WebviewBuilder<R> {
    let builder = WebviewBuilder::new(label, url);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(BROWSER_ARGS);
    builder
}

#[cfg(target_os = "linux")]
mod imp {
    use tauri::webview::WebviewBuilder;
    use tauri::{AppHandle, Manager, Runtime, Webview, WebviewUrl};
    use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebViewExt};

    pub struct ShellProcess(webkit2gtk::WebView);

    unsafe impl Send for ShellProcess {}
    unsafe impl Sync for ShellProcess {}

    fn default_env(key: &str, value: &str) {
        if std::env::var_os(key).is_none() {
            std::env::set_var(key, value);
        }
    }

    pub fn prepare(safe: bool) {
        if safe || std::env::var_os("ZIPTO_SAFE_RENDER").is_some() {
            default_env("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }

    pub fn tune<R: Runtime>(webview: &Webview<R>) {
        let _ = webview.with_webview(|platform| {
            let Some(settings) = platform.inner().settings() else { return };
            settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Always);
            settings.set_enable_webgl(true);
        });
    }

    pub fn share_shell(app: &AppHandle, shell: &Webview) {
        let app = app.clone();
        let _ = shell.with_webview(move |platform| {
            app.manage(ShellProcess(platform.inner()));
        });
    }

    pub fn bundled(app: &AppHandle, label: String, url: WebviewUrl) -> WebviewBuilder<tauri::Wry> {
        let builder = super::builder(label, url);
        match app.try_state::<ShellProcess>() {
            Some(shell) => builder.with_related_view(shell.0.clone()),
            None => builder,
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use tauri::webview::WebviewBuilder;
    use tauri::{AppHandle, Runtime, Webview, WebviewUrl};

    pub fn tune<R: Runtime>(_webview: &Webview<R>) {}

    pub fn share_shell(_app: &AppHandle, _shell: &Webview) {}

    pub fn bundled(_app: &AppHandle, label: String, url: WebviewUrl) -> WebviewBuilder<tauri::Wry> {
        super::builder(label, url)
    }
}

#[cfg(target_os = "linux")]
pub fn prepare(safe: bool) {
    imp::prepare(safe);
}

pub fn tune<R: Runtime>(webview: &Webview<R>) {
    imp::tune(webview);
}

pub fn share_shell(app: &AppHandle, shell: &Webview) {
    imp::share_shell(app, shell);
}

pub fn bundled(app: &AppHandle, label: String, url: WebviewUrl) -> WebviewBuilder<tauri::Wry> {
    imp::bundled(app, label, url)
}

#[cfg(windows)]
pub fn clear_orphans(app: &AppHandle) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    use tauri::Manager;

    let Ok(dir) = app.path().app_local_data_dir() else { return };
    let dir = dir.to_string_lossy().to_lowercase();
    let Ok(mut system) = System::new() else { return };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let pids: Vec<Pid> = system
        .processes()
        .iter()
        .filter(|(_, process)| process.name().eq_ignore_ascii_case("msedgewebview2.exe"))
        .map(|(pid, _)| *pid)
        .collect();
    if pids.is_empty() {
        return;
    }
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        false,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let mut closing = Vec::new();
    for pid in &pids {
        let Some(process) = system.process(*pid) else { continue };
        let ours = process.cmd().iter().any(|arg| {
            let arg = arg.to_string_lossy().to_lowercase();
            arg.starts_with("--user-data-dir=") && arg.contains(&dir)
        });
        if ours {
            if let Some(handle) = terminate(pid.as_u32()) {
                closing.push(handle);
            }
        }
    }
    if closing.is_empty() {
        return;
    }
    crate::crash::note("closed WebView2 processes left over from an earlier run");
    for handle in closing {
        unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObject(handle, 3000);
            windows_sys::Win32::Foundation::CloseHandle(handle);
        }
    }
}

#[cfg(windows)]
fn terminate(pid: u32) -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};

    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return None;
        }
        if TerminateProcess(handle, 1) == 0 {
            CloseHandle(handle);
            return None;
        }
        Some(handle)
    }
}

#[cfg(not(windows))]
pub fn clear_orphans(_app: &AppHandle) {}
