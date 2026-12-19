use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};

use crate::layout;
use crate::settings::Look;

const LABEL_PREFIX: &str = "tip-";
const WIDTH: f64 = 240.0;
const HEIGHT: f64 = 64.0;
const GAP: f64 = 2.0;
const MAX_TEXT: usize = 160;

pub struct TipState(Mutex<u32>);

impl TipState {
    pub fn new() -> Self {
        Self(Mutex::new(0))
    }
}

#[derive(Clone, Serialize)]
struct TipInfo {
    text: String,
    arrow: f64,
    theme: BTreeMap<String, String>,
    look: Look,
}

fn built(app: &AppHandle) -> u32 {
    app.try_state::<TipState>().map(|state| *state.0.lock().unwrap_or_else(|e| e.into_inner())).unwrap_or(0)
}

fn label(built: u32) -> String {
    format!("{LABEL_PREFIX}{built}")
}

fn current(app: &AppHandle) -> Option<Webview> {
    app.get_webview(&label(built(app)))
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_window(layout::MAIN).ok_or(tauri::Error::WindowNotFound)?;
    let built = {
        let state = app.state::<TipState>();
        let mut built = state.0.lock().unwrap_or_else(|e| e.into_inner());
        *built += 1;
        *built
    };
    let tip = window.add_child(
        crate::engine::bundled(app, label(built), WebviewUrl::App("tip.html".into())).transparent(true).focused(false),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(WIDTH, HEIGHT),
    )?;
    tip.hide()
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

pub fn hide(app: &AppHandle) {
    if let Some(tip) = current(app) {
        let _ = tip.hide();
    }
}

fn window_size(app: &AppHandle) -> Option<LogicalSize<f64>> {
    let window = app.get_window(layout::MAIN)?;
    Some(window.inner_size().ok()?.to_logical::<f64>(window.scale_factor().ok()?))
}

#[tauri::command]
pub fn shell_tip(text: String, x: f64, y: f64, app: AppHandle) {
    let text: String = text.trim().chars().take(MAX_TEXT).collect();
    if text.is_empty() || !x.is_finite() || !y.is_finite() {
        hide(&app);
        return;
    }
    let (Some(tip), Some(size)) = (current(&app), window_size(&app)) else { return };
    let left = (x - WIDTH / 2.0).clamp(0.0, (size.width - WIDTH).max(0.0));
    let top = (y + GAP).clamp(0.0, (size.height - HEIGHT).max(0.0));
    let info = TipInfo {
        text,
        arrow: x - left,
        theme: crate::current_theme(&app),
        look: crate::menu::settings(&app).look(),
    };
    let _ = tip.set_position(LogicalPosition::new(left, top));
    let _ = app.emit_to(EventTarget::webview(tip.label()), "tip-show", info);
    let _ = tip.show();
}

#[tauri::command]
pub fn shell_tip_hide(app: AppHandle) {
    hide(&app);
}
