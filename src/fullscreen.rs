use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, Webview};

use crate::layout;

static REVEALED: AtomicBool = AtomicBool::new(false);

pub fn revealed() -> bool {
    REVEALED.load(Ordering::Relaxed)
}

fn refresh(app: &AppHandle) {
    if let Some(window) = app.get_window(layout::MAIN) {
        layout::apply(&window);
    }
    crate::emit_window_state(app);
}

pub fn toggle(app: &AppHandle) -> Result<bool, String> {
    let window = app.get_window(layout::MAIN).ok_or("no window")?;
    let next = !window.is_fullscreen().map_err(|e| e.to_string())?;
    REVEALED.store(false, Ordering::Relaxed);
    window.set_fullscreen(next).map_err(|e| e.to_string())?;
    refresh(app);
    Ok(next)
}

pub fn reveal(app: &AppHandle, show: bool) {
    let fullscreen = app.get_window(layout::MAIN).is_some_and(|window| window.is_fullscreen().unwrap_or(false));
    let show = fullscreen && (show || crate::menu::is_open(app));
    if REVEALED.swap(show, Ordering::Relaxed) != show {
        refresh(app);
    }
}

#[tauri::command]
pub fn shell_reveal(show: bool, app: AppHandle) {
    reveal(&app, show);
}

#[cfg(windows)]
pub fn hotkey(webview: &Webview, app: AppHandle) {
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;

    const VK_F11: u32 = 0x7A;

    let _ = webview.with_webview(move |platform| unsafe {
        let controller = platform.controller();
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = Default::default();
            args.KeyEventKind(&mut kind)?;
            let mut key = 0u32;
            args.VirtualKey(&mut key)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || key != VK_F11 {
                return Ok(());
            }
            args.SetHandled(true)?;
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                let _ = toggle(&app);
            });
            Ok(())
        }));
        let mut token = 0i64;
        let _ = controller.add_AcceleratorKeyPressed(&handler, &mut token);
    });
}

#[cfg(target_os = "linux")]
pub fn hotkey(webview: &Webview, app: AppHandle) {
    use gtk::gdk::keys::constants::F11;
    use gtk::glib::Propagation;
    use gtk::prelude::WidgetExt;

    let _ = webview.with_webview(move |platform| {
        platform.inner().connect_key_press_event(move |_, event| {
            if event.keyval() != F11 {
                return Propagation::Proceed;
            }
            let _ = toggle(&app);
            Propagation::Stop
        });
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn hotkey(_webview: &Webview, _app: AppHandle) {}
