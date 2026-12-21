use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, State, WebviewUrl};

use crate::layout;
use crate::presence::{Presence, Update};
use crate::settings::{self, Colors, Settings};

const LABEL_PREFIX: &str = "menu-";
const WIDTH: f64 = 248.0;
const DEFAULT_HEIGHT: f64 = 320.0;
const MIN_HEIGHT: f64 = 40.0;
const MAX_HEIGHT: f64 = 960.0;
const EDGE_GAP: f64 = 8.0;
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
    built: u32,
}

pub struct MenuState(Mutex<Popover>);

impl MenuState {
    pub fn new() -> Self {
        Self(Mutex::new(Popover::default()))
    }
}

#[derive(Clone, Serialize)]
pub struct MenuInfo {
    discord: bool,
    zoom: f64,
    start_fullscreen: bool,
    colors: Colors,
    radius: Option<u8>,
    version: String,
    theme: BTreeMap<String, String>,
    update: Option<String>,
}

fn popover(app: &AppHandle) -> std::sync::MutexGuard<'_, Popover> {
    app.state::<MenuState>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

fn label(built: u32) -> String {
    format!("{LABEL_PREFIX}{built}")
}

fn current(app: &AppHandle) -> Option<tauri::Webview> {
    let built = popover(app).built;
    app.get_webview(&label(built))
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_window(layout::MAIN).ok_or(tauri::Error::WindowNotFound)?;
    let built = {
        let mut state = popover(app);
        state.built += 1;
        state.open = false;
        state.built
    };
    let menu = window.add_child(
        crate::engine::bundled(app, label(built), WebviewUrl::App("menu.html".into())).transparent(true),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(WIDTH, DEFAULT_HEIGHT),
    )?;
    menu.hide()
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    build(app)
}

pub fn rebuild(app: &AppHandle) {
    let old = current(app);
    if build(app).is_ok() {
        if let Some(old) = old {
            let _ = old.close();
        }
    }
}

pub fn settings(app: &AppHandle) -> Settings {
    app.state::<AppSettings>().0.lock().map(|s| s.clone()).unwrap_or_default()
}

fn info(app: &AppHandle) -> MenuInfo {
    let current = settings(app);
    MenuInfo {
        discord: current.discord_presence,
        zoom: current.zoom,
        start_fullscreen: current.start_fullscreen,
        colors: current.colors,
        radius: current.radius,
        version: app.package_info().version.to_string(),
        theme: crate::current_theme(app),
        update: crate::updater::version(app),
    }
}

pub fn open(app: &AppHandle, right: f64, top: f64) {
    let Some(menu) = current(app) else { return };
    let height = {
        let mut state = popover(app);
        let just_closed = state.closed_at.is_some_and(|at| at.elapsed() < REOPEN_GUARD);
        if state.open || just_closed {
            return;
        }
        state.open = true;
        state.height.unwrap_or(DEFAULT_HEIGHT)
    };
    crate::tip::hide(app);
    let x = (right - WIDTH).max(0.0);
    let _ = menu.set_position(LogicalPosition::new(x, top));
    let _ = menu.set_size(LogicalSize::new(WIDTH, height));
    let _ = app.emit_to(EventTarget::webview(menu.label()), "menu-open", info(app));
    let _ = menu.show();
    let _ = menu.set_focus();
}

pub fn is_open(app: &AppHandle) -> bool {
    app.try_state::<MenuState>().and_then(|state| state.0.lock().ok().map(|p| p.open)).unwrap_or(false)
}

pub fn close(app: &AppHandle) {
    {
        let mut state = popover(app);
        if !state.open {
            return;
        }
        state.open = false;
        state.closed_at = Some(Instant::now());
    }
    if let Some(menu) = current(app) {
        let _ = menu.hide();
    }
    crate::stats::release(app);
    let _ = app.emit_to(EventTarget::webview(layout::SHELL), "menu-closed", ());
}

fn edit(app: &AppHandle, save: bool, change: impl FnOnce(&mut Settings)) -> Settings {
    let state = app.state::<AppSettings>();
    let mut guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut guard);
    if save {
        settings::save(app, &guard);
    }
    guard.clone()
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Settings {
    edit(app, true, change)
}

pub fn toggle_safe_rendering(app: &AppHandle) -> bool {
    update(app, |s| s.safe_rendering = !s.safe_rendering).safe_rendering
}

pub fn toggle_muted(app: &AppHandle) -> bool {
    update(app, |s| s.muted = !s.muted).muted
}

pub fn apply_zoom(app: &AppHandle, zoom: f64) {
    for label in std::iter::once(layout::CONTENT.to_string()).chain(crate::tabs::labels(app)) {
        if let Some(view) = app.get_webview(&label) {
            let _ = view.set_zoom(zoom);
        }
    }
}

fn zoom(app: &AppHandle, name: &str) {
    let saved = update(app, |s| {
        s.zoom = match name {
            "zoom_in" => (s.zoom + ZOOM_STEP).min(ZOOM_MAX),
            "zoom_out" => (s.zoom - ZOOM_STEP).max(ZOOM_MIN),
            _ => 1.0,
        };
        s.zoom = (s.zoom * 10.0).round() / 10.0;
    });
    apply_zoom(app, saved.zoom);
}

fn run(app: &AppHandle, name: &str) -> bool {
    match name {
        "reload" => {
            if let Some(view) = app.get_webview(&crate::tabs::active_label(app)) {
                let _ = view.reload();
            }
            true
        }
        "zoom_in" | "zoom_out" | "zoom_reset" => {
            zoom(app, name);
            false
        }
        "discord" => {
            let saved = update(app, |s| s.discord_presence = !s.discord_presence);
            app.state::<Presence>().send(Update::Enabled(saved.discord_presence));
            false
        }
        "start_fullscreen" => {
            update(app, |s| s.start_fullscreen = !s.start_fullscreen);
            false
        }
        "colors_reset" => {
            let saved = update(app, |s| s.colors = Colors::default());
            crate::emit_look(app, &saved);
            false
        }
        "credit_hxmada" | "credit_ghost" => {
            let url = if name == "credit_hxmada" { "https://hxmada.dev" } else { "https://drip.sbs/ghost" };
            if let Ok(url) = url::Url::parse(url) {
                crate::tabs::open_link(app, url);
            }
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
pub fn menu_color(key: String, value: Option<String>, save: bool, app: AppHandle) -> Result<MenuInfo, String> {
    let mut colors = settings(&app).colors;
    if !colors.set(&key, value) {
        return Err("invalid colour".into());
    }
    let saved = edit(&app, save, |s| s.colors = colors);
    crate::emit_look(&app, &saved);
    Ok(info(&app))
}

#[tauri::command]
pub fn menu_radius(value: Option<u8>, save: bool, app: AppHandle) -> Result<MenuInfo, String> {
    let radius = match value {
        Some(value) => Some(settings::clean_radius(value).ok_or("invalid radius")?),
        None => None,
    };
    let saved = edit(&app, save, |s| s.radius = radius);
    crate::emit_look(&app, &saved);
    Ok(info(&app))
}

#[tauri::command]
pub fn menu_close(app: AppHandle) {
    close(&app);
}

#[tauri::command]
pub fn menu_size(height: f64, app: AppHandle, state: State<'_, MenuState>) {
    if !height.is_finite() {
        return;
    }
    let built = state.0.lock().map(|popover| popover.built).unwrap_or(0);
    let Some(menu) = app.get_webview(&label(built)) else { return };
    let height = height.clamp(MIN_HEIGHT, MAX_HEIGHT).min(room_below(&app, &menu));
    if let Ok(mut popover) = state.0.lock() {
        popover.height = Some(height);
    }
    let _ = menu.set_size(LogicalSize::new(WIDTH, height));
}

fn room_below(app: &AppHandle, menu: &tauri::Webview) -> f64 {
    let Some(window) = app.get_window(layout::MAIN) else { return MAX_HEIGHT };
    let Ok(scale) = window.scale_factor() else { return MAX_HEIGHT };
    let (Ok(size), Ok(position)) = (window.inner_size(), menu.position()) else { return MAX_HEIGHT };
    let room = size.to_logical::<f64>(scale).height - position.to_logical::<f64>(scale).y - EDGE_GAP;
    room.max(MIN_HEIGHT)
}
