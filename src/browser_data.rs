use tauri::{Runtime, Webview};

#[derive(Clone, Copy)]
pub enum Kind {
    Cache,
    Session,
}

#[cfg(windows)]
pub fn clear<R: Runtime>(webview: &Webview<R>, kind: Kind, done: impl FnOnce() + Send + 'static) {
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    let kinds = match kind {
        Kind::Cache => {
            COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS
        }
        Kind::Session => {
            COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES
                | COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
        }
    };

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
pub fn clear<R: Runtime>(_webview: &Webview<R>, _kind: Kind, done: impl FnOnce() + Send + 'static) {
    done();
}
