use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, Window};
use tauri_plugin_opener::OpenerExt;

use crate::browser_data;
use crate::layout;
use crate::presence::{Presence, Update};
use crate::settings::{self, Settings};

pub const MENU: &str = "menu";
const WIDTH: f64 = 248.0;
const DEFAULT_HEIGHT: f64 = 320.0;
const REOPEN_GUARD: Duration = Duration::from_millis(250);
const ZOOM_STEP: f64 = 0.1;
const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 2.0;

pub struct AppSettings(pub Mutex<Settings>);

#[derive(Default)]
struct Popover {
    open: bool,
    closed_at: Option<Instant>,
    height: Option<f64>,
}

pub struct MenuState(Mutex<Popover>);

#[derive(Clone, Serialize)]
pub struct MenuInfo {
    discord: bool,
    zoom: f64,
    version: String,
    theme: BTreeMap<String, String>,
    can_clear_cache: bool,
    update: Option<String>,
}

pub fn create(window: &Window) -> tauri::Result<()> {
    window.app_handle().manage(MenuState(Mutex::new(Popover::default())));
    let menu = window.add_child(
        WebviewBuilder::new(MENU, WebviewUrl::App("menu.html".into())).transparent(true),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(WIDTH, DEFAULT_HEIGHT),
    )?;
    menu.hide()
}

fn info(app: &AppHandle) -> MenuInfo {
    let current = app.state::<AppSettings>().0.lock().map(|s| s.clone()).unwrap_or_default();
    MenuInfo {
        discord: current.discord_presence,
        zoom: current.zoom,
        version: app.package_info().version.to_string(),
        theme: crate::current_theme(app),
        can_clear_cache: browser_data::CAN_CLEAR_CACHE,
        update: crate::updater::version(app),
    }
}

pub fn open(app: &AppHandle, right: f64, top: f64) {
    let Some(menu) = app.get_webview(MENU) else { return };
    let state = app.state::<MenuState>();
    let height = {
        let Ok(mut popover) = state.0.lock() else { return };
        let just_closed = popover.closed_at.is_some_and(|at| at.elapsed() < REOPEN_GUARD);
        if popover.open || just_closed {
            return;
        }
        popover.open = true;
        popover.height.unwrap_or(DEFAULT_HEIGHT)
    };
    let x = (right - WIDTH).max(0.0);
    let _ = menu.set_position(LogicalPosition::new(x, top));
    let _ = menu.set_size(LogicalSize::new(WIDTH, height));
    let _ = app.emit_to(EventTarget::webview(MENU), "menu-open", info(app));
    let _ = menu.show();
    let _ = menu.set_focus();
}

pub fn is_open(app: &AppHandle) -> bool {
    app.try_state::<MenuState>().and_then(|state| state.0.lock().ok().map(|p| p.open)).unwrap_or(false)
}

pub fn close(app: &AppHandle) {
    let state = app.state::<MenuState>();
    if let Ok(mut popover) = state.0.lock() {
        if !popover.open {
            return;
        }
        popover.open = false;
        popover.closed_at = Some(Instant::now());
    }
    if let Some(menu) = app.get_webview(MENU) {
        let _ = menu.hide();
    }
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Settings {
    let state = app.state::<AppSettings>();
    let mut guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut guard);
    settings::save(app, &guard);
    guard.clone()
}

pub fn apply_zoom(app: &AppHandle, zoom: f64) {
    if let Some(content) = app.get_webview(layout::CONTENT) {
        let _ = content.set_zoom(zoom);
    }
}

fn run(app: &AppHandle, name: &str) -> bool {
    let content = app.get_webview(layout::CONTENT);

    match name {
        "reload" => {
            if let Some(content) = content {
                let _ = content.eval("location.reload()");
            }
            true
        }
        "browser" => {
            if let Some(url) = content.and_then(|c| c.url().ok()) {
                crate::open_outside(app, &url);
            }
            true
        }
        "zoom_in" | "zoom_out" | "zoom_reset" => {
            let saved = update(app, |s| {
                s.zoom = match name {
                    "zoom_in" => (s.zoom + ZOOM_STEP).min(ZOOM_MAX),
                    "zoom_out" => (s.zoom - ZOOM_STEP).max(ZOOM_MIN),
                    _ => 1.0,
                };
                s.zoom = (s.zoom * 10.0).round() / 10.0;
            });
            apply_zoom(app, saved.zoom);
            false
        }
        "discord" => {
            let saved = update(app, |s| s.discord_presence = !s.discord_presence);
            app.state::<Presence>().send(Update::Enabled(saved.discord_presence));
            false
        }
        "cache" => {
            if let Some(content) = content {
                let reload = content.clone();
                browser_data::clear_cache(&content, move || {
                    let _ = reload.eval("location.reload()");
                });
            }
            true
        }
        "credit_hxmada" | "credit_ghost" => {
            let url = if name == "credit_hxmada" { "https://hxmada.dev" } else { "https://drip.sbs/ghost" };
            let _ = app.opener().open_url(url, None::<&str>);
            true
        }
        "update" => {
            crate::updater::install(app);
            true
        }
        _ => false,
    }
}

#[tauri::command]
pub fn menu_state(app: AppHandle) -> MenuInfo {
    info(&app)
}

#[tauri::command]
pub fn menu_action(name: String, app: AppHandle) -> MenuInfo {
    if run(&app, &name) {
        close(&app);
    }
    info(&app)
}

#[tauri::command]
pub fn menu_close(app: AppHandle) {
    close(&app);
}

#[tauri::command]
pub fn menu_size(height: f64, app: AppHandle, state: State<'_, MenuState>) {
    let height = height.clamp(40.0, 600.0);
    if let Ok(mut popover) = state.0.lock() {
        popover.height = Some(height);
    }
    if let Some(menu) = app.get_webview(MENU) {
        let _ = menu.set_size(LogicalSize::new(WIDTH, height));
    }
}
