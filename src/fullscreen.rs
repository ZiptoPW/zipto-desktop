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

#[cfg(not(windows))]
pub fn hotkey(_webview: &Webview, _app: AppHandle) {}

#[cfg(windows)]
pub fn watch_top_edge(app: AppHandle) {
    use std::time::Duration;

    const EDGE: f64 = 2.0;
    const MARGIN: f64 = 24.0;

    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        let Some(window) = app.get_window(layout::MAIN) else { return };
        if !window.is_fullscreen().unwrap_or(false) {
            if REVEALED.swap(false, Ordering::Relaxed) {
                let app = app.clone();
                let _ = app.clone().run_on_main_thread(move || refresh(&app));
            }
            continue;
        }
        let (Ok(cursor), Ok(origin), Ok(size), Ok(scale)) =
            (window.cursor_position(), window.outer_position(), window.outer_size(), window.scale_factor())
        else {
            continue;
        };
        let x = cursor.x - f64::from(origin.x);
        let y = (cursor.y - f64::from(origin.y)) / scale;
        let inside = x >= 0.0 && x <= f64::from(size.width);
        let show = if revealed() {
            crate::menu::is_open(&app) || (inside && (0.0..=layout::TITLE_BAR + MARGIN).contains(&y))
        } else {
            inside && (0.0..=EDGE).contains(&y)
        };
        if show != revealed() {
            REVEALED.store(show, Ordering::Relaxed);
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || refresh(&app));
        }
    });
}

#[cfg(not(windows))]
pub fn watch_top_edge(_app: AppHandle) {}
