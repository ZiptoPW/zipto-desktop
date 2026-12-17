use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::layout;

const SAFE: &str = "safe_rendering";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Zipto", true, None::<&str>)?;
    let hotel = MenuItem::with_id(app, "hotel", "Enter Hotel", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let safe = CheckMenuItem::with_id(app, SAFE, "Compatibility rendering (restarts)", true, crate::menu::settings(app).safe_rendering, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = if cfg!(target_os = "linux") {
        Menu::with_items(app, &[&open, &hotel, &separator, &safe, &quit])?
    } else {
        Menu::with_items(app, &[&open, &hotel, &separator, &quit])?
    };

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Zipto")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => crate::show_main(app),
            "hotel" => {
                crate::show_main(app);
                if let Some(content) = app.get_webview(layout::CONTENT) {
                    let home = app.state::<crate::Home>();
                    if let Ok(url) = home.0.join("/client") {
                        let _ = content.navigate(url);
                    }
                }
            }
            SAFE => {
                crate::menu::toggle_safe_rendering(app);
                app.restart();
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
