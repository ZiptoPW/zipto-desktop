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

    pub fn prepare(_safe: bool) {}

    pub fn tune<R: Runtime>(_webview: &Webview<R>) {}

    pub fn share_shell(_app: &AppHandle, _shell: &Webview) {}

    pub fn bundled(_app: &AppHandle, label: String, url: WebviewUrl) -> WebviewBuilder<tauri::Wry> {
        super::builder(label, url)
    }
}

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
