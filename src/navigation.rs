use tauri::{AppHandle, Webview};
use url::Url;

const EMBED_HOSTS: &[&str] = &["challenges.cloudflare.com"];

pub fn keeps_main(url: &Url, home: &Url) -> bool {
    crate::is_internal_scheme(url) || crate::stays_in_app(url, home)
}

fn keeps_frame(url: &Url, home: &Url) -> bool {
    keeps_main(url, home) || url.host_str().is_some_and(|host| EMBED_HOSTS.contains(&host))
}

#[cfg(not(target_os = "linux"))]
pub fn allow_main(app: &AppHandle, home: &Url, url: &Url) -> bool {
    if keeps_main(url, home) {
        return true;
    }
    crate::tabs::open_link(app, url.clone());
    false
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
                        && !super::keeps_frame(&url, &home);
                    if leaves_app {
                        args.SetCancel(true)?;
                        crate::tabs::open_link(&app, url);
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

#[cfg(target_os = "linux")]
pub fn guard(webview: &Webview, app: AppHandle, home: Url) {
    use webkit2gtk::glib::prelude::Cast;
    use webkit2gtk::{
        NavigationPolicyDecision, NavigationPolicyDecisionExt, PolicyDecisionExt, PolicyDecisionType,
        ResponsePolicyDecision, ResponsePolicyDecisionExt, URIRequestExt, WebViewExt,
    };

    let _ = webview.with_webview(move |platform| {
        platform.inner().connect_decide_policy(move |_, decision, kind| {
            let blocked = match kind {
                PolicyDecisionType::NavigationAction => decision
                    .downcast_ref::<NavigationPolicyDecision>()
                    .and_then(|decision| decision.navigation_action())
                    .filter(|action| action.is_user_gesture())
                    .and_then(|action| action.request())
                    .and_then(|request| request.uri())
                    .and_then(|uri| Url::parse(&uri).ok())
                    .filter(|url| !keeps_frame(url, &home)),
                PolicyDecisionType::Response => decision
                    .downcast_ref::<ResponsePolicyDecision>()
                    .filter(|decision| decision.is_main_frame_main_resource())
                    .and_then(|decision| decision.request())
                    .and_then(|request| request.uri())
                    .and_then(|uri| Url::parse(&uri).ok())
                    .filter(|url| !keeps_main(url, &home)),
                _ => None,
            };
            let Some(url) = blocked else { return false };
            decision.ignore();
            crate::tabs::open_link(&app, url);
            true
        });
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn guard(_webview: &Webview, _app: AppHandle, _home: Url) {}
