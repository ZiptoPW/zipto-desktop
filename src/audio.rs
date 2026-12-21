use tauri::{AppHandle, Manager, Webview};

use crate::layout;

#[cfg(windows)]
pub fn set_muted(webview: &Webview, muted: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;

    let _ = webview.with_webview(move |platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else { return };
        if let Ok(core) = core.cast::<ICoreWebView2_8>() {
            let _ = core.SetIsMuted(muted);
        }
    });
}

#[cfg(target_os = "linux")]
pub fn set_muted(webview: &Webview, muted: bool) {
    use webkit2gtk::WebViewExt;

    let _ = webview.with_webview(move |platform| platform.inner().set_is_muted(muted));
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn set_muted(_webview: &Webview, _muted: bool) {}

pub fn apply(app: &AppHandle, muted: bool) {
    for label in std::iter::once(layout::CONTENT.to_string()).chain(crate::tabs::labels(app)) {
        if let Some(view) = app.get_webview(&label) {
            set_muted(&view, muted);
        }
    }
}

#[tauri::command]
pub fn shell_mute(app: AppHandle) -> bool {
    let muted = crate::menu::toggle_muted(&app);
    apply(&app, muted);
    muted
}
