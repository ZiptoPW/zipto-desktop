use tauri::{Runtime, Webview};

#[cfg(windows)]
pub fn clear_cache<R: Runtime>(webview: &Webview<R>, done: impl FnOnce() + Send + 'static) {
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
        | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
        | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS;

    let _ = webview.with_webview(move |platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else { return };
        let Ok(core) = core.cast::<ICoreWebView2_13>() else { return };
        let Ok(profile) = core.Profile() else { return };
        let Ok(profile) = profile.cast::<ICoreWebView2Profile2>() else { return };
        let mut done = Some(done);
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |_| {
            if let Some(done) = done.take() {
                done();
            }
            Ok(())
        }));
        let _ = profile.ClearBrowsingData(kinds, &handler);
    });
}

#[cfg(not(windows))]
pub fn clear_cache<R: Runtime>(_webview: &Webview<R>, done: impl FnOnce() + Send + 'static) {
    done();
}

pub const CAN_CLEAR_CACHE: bool = cfg!(windows);
