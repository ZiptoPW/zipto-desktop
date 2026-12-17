use tauri::{AppHandle, Webview};
use url::Url;

const EMBED_HOSTS: &[&str] = &["challenges.cloudflare.com"];

fn keep_in_frame(url: &Url, home: &Url) -> bool {
    if crate::is_internal_scheme(url) || crate::stays_in_app(url, home) {
        return true;
    }
    url.host_str().is_some_and(|host| EMBED_HOSTS.contains(&host))
}

#[cfg(windows)]
pub fn guard(webview: &Webview, app: AppHandle, home: Url) {
    use webview2_com::NavigationStartingEventHandler;
    use windows_core::{BOOL, PWSTR};

    let _ = webview.with_webview(move |platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else { return };
        let handler = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut user = BOOL::default();
            args.IsUserInitiated(&mut user)?;
            if !user.as_bool() {
                return Ok(());
            }
            let mut raw = PWSTR::null();
            args.Uri(&mut raw)?;
            let Ok(url) = Url::parse(&webview2_com::take_pwstr(raw)) else { return Ok(()) };
            if keep_in_frame(&url, &home) {
                return Ok(());
            }
            args.SetCancel(true)?;
            crate::open_outside(&app, &url);
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_FrameNavigationStarting(&handler, &mut token);
    });
}

#[cfg(not(windows))]
pub fn guard(_webview: &Webview, _app: AppHandle, _home: Url) {}
