use tauri::{Runtime, Webview};

#[cfg(windows)]
pub fn enable<R: Runtime>(webview: &Webview<R>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings4;
    use windows_core::Interface;

    let _ = webview.with_webview(|platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else { return };
        let Ok(settings) = core.Settings() else { return };
        let Ok(settings) = settings.cast::<ICoreWebView2Settings4>() else { return };
        let _ = settings.SetIsPasswordAutosaveEnabled(true);
        let _ = settings.SetIsGeneralAutofillEnabled(true);
        #[cfg(debug_assertions)]
        {
            let mut saved = windows_core::BOOL::default();
            let _ = settings.IsPasswordAutosaveEnabled(&mut saved);
            eprintln!("password autosave: {}", saved.as_bool());
        }
    });
}

#[cfg(not(windows))]
pub fn enable<R: Runtime>(_webview: &Webview<R>) {}
