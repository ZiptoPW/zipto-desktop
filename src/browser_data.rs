use tauri::{Runtime, Webview};

#[derive(Clone, Copy)]
pub enum Data {
    Cache,
    Cookies,
}

#[cfg(windows)]
pub fn clear<R: Runtime>(webview: &Webview<R>, data: Data, done: impl FnOnce() + Send + 'static) {
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    let kinds = match data {
        Data::Cache => {
            COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
                | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS
        }
        Data::Cookies => COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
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

#[cfg(target_os = "linux")]
pub fn clear<R: Runtime>(webview: &Webview<R>, data: Data, done: impl FnOnce() + Send + 'static) {
    use webkit2gtk::{WebViewExt, WebsiteDataManagerExtManual, WebsiteDataTypes};

    let types = match data {
        Data::Cache => {
            WebsiteDataTypes::DISK_CACHE
                | WebsiteDataTypes::MEMORY_CACHE
                | WebsiteDataTypes::DOM_CACHE
                | WebsiteDataTypes::SERVICE_WORKER_REGISTRATIONS
        }
        Data::Cookies => WebsiteDataTypes::COOKIES,
    };

    let _ = webview.with_webview(move |platform| {
        let Some(manager) = platform.inner().website_data_manager() else { return done() };
        manager.clear(types, webkit2gtk::glib::TimeSpan::from_seconds(0), None::<&webkit2gtk::gio::Cancellable>, move |_| done());
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn clear<R: Runtime>(_webview: &Webview<R>, _data: Data, done: impl FnOnce() + Send + 'static) {
    done();
}
