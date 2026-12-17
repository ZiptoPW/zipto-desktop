use tauri::{AppHandle, Webview};
use url::Url;

fn keep_in_frame(url: &Url, home: &Url) -> bool {
    crate::is_internal_scheme(url) || crate::stays_in_app(url, home)
}

#[cfg(windows)]
mod imp {
    use std::sync::{Arc, Mutex};

    use tauri::{AppHandle, Webview};
    use url::Url;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Frame, ICoreWebView2Frame2, ICoreWebView2Frame7, ICoreWebView2_4,
    };
    use webview2_com::{
        FrameChildFrameCreatedEventHandler, FrameCreatedEventHandler,
        FrameNavigationStartingEventHandler,
    };
    use windows_core::{Interface, BOOL, PWSTR};

    fn watch(frame: ICoreWebView2Frame, app: AppHandle, home: Url) {
        let current: Arc<Mutex<Option<Url>>> = Arc::new(Mutex::new(None));
        unsafe {
            if let Ok(frame2) = frame.cast::<ICoreWebView2Frame2>() {
                let (app, home) = (app.clone(), home.clone());
                let handler = FrameNavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    let Ok(url) = Url::parse(&webview2_com::take_pwstr(raw)) else { return Ok(()) };
                    let mut user = BOOL::default();
                    args.IsUserInitiated(&mut user)?;
                    let Ok(mut current) = current.lock() else { return Ok(()) };
                    let leaves_app = user.as_bool()
                        && current.as_ref().is_some_and(|page| crate::stays_in_app(page, &home))
                        && !super::keep_in_frame(&url, &home);
                    if leaves_app {
                        args.SetCancel(true)?;
                        crate::open_outside(&app, &url);
                        return Ok(());
                    }
                    *current = Some(url);
                    Ok(())
                }));
                let mut token = 0i64;
                let _ = frame2.add_NavigationStarting(&handler, &mut token);
            }
            if let Ok(frame7) = frame.cast::<ICoreWebView2Frame7>() {
                let handler = FrameChildFrameCreatedEventHandler::create(Box::new(move |_, args| {
                    if let Some(child) = args.and_then(|args| args.Frame().ok()) {
                        watch(child, app.clone(), home.clone());
                    }
                    Ok(())
                }));
                let mut token = 0i64;
                let _ = frame7.add_FrameCreated(&handler, &mut token);
            }
        }
    }

    pub fn guard(webview: &Webview, app: AppHandle, home: Url) {
        let _ = webview.with_webview(move |platform| unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else { return };
            let Ok(core) = core.cast::<ICoreWebView2_4>() else { return };
            let handler = FrameCreatedEventHandler::create(Box::new(move |_, args| {
                if let Some(frame) = args.and_then(|args| args.Frame().ok()) {
                    watch(frame, app.clone(), home.clone());
                }
                Ok(())
            }));
            let mut token = 0i64;
            let _ = core.add_FrameCreated(&handler, &mut token);
        });
    }
}

#[cfg(windows)]
pub fn guard(webview: &Webview, app: AppHandle, home: Url) {
    imp::guard(webview, app, home);
}

#[cfg(not(windows))]
pub fn guard(_webview: &Webview, _app: AppHandle, _home: Url) {
    let _ = keep_in_frame;
}
