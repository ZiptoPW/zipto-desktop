use tauri::{LogicalPosition, LogicalSize, Manager, Runtime, Window};

pub const MAIN: &str = "main";
pub const SHELL: &str = "shell";
pub const CONTENT: &str = "content";

pub const TITLE_BAR: f64 = 40.0;
const EDGE: f64 = 1.0;

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn position(self) -> LogicalPosition<f64> {
        LogicalPosition::new(self.x, self.y)
    }

    pub fn size(self) -> LogicalSize<f64> {
        LogicalSize::new(self.width, self.height)
    }
}

pub const PEEK: f64 = 2.0;

pub fn content_bounds(width: f64, height: f64, fullscreen: bool, revealed: bool, maximized: bool) -> Rect {
    if fullscreen {
        let y = if revealed { TITLE_BAR } else { PEEK };
        return Rect { x: 0.0, y, width, height: (height - PEEK).max(1.0) };
    }
    let edge = if maximized { 0.0 } else { EDGE };
    Rect {
        x: edge,
        y: TITLE_BAR,
        width: (width - edge * 2.0).max(1.0),
        height: (height - TITLE_BAR - edge).max(1.0),
    }
}

pub fn content_rect<R: Runtime>(window: &Window<R>) -> Option<Rect> {
    let size = window.inner_size().ok()?.to_logical::<f64>(window.scale_factor().ok()?);
    Some(content_bounds(
        size.width,
        size.height,
        window.is_fullscreen().unwrap_or(false),
        crate::fullscreen::revealed(),
        window.is_maximized().unwrap_or(false),
    ))
}

pub fn apply(window: &Window) {
    let Ok(size) = window.inner_size() else { return };
    let Ok(scale) = window.scale_factor() else { return };
    let size = size.to_logical::<f64>(scale);
    let Some(rect) = content_rect(window) else { return };
    let app = window.app_handle();

    if let Some(shell) = app.get_webview(SHELL) {
        let _ = shell.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = shell.set_size(LogicalSize::new(size.width, size.height));
    }

    for label in std::iter::once(CONTENT.to_string()).chain(crate::tabs::labels(app)) {
        if let Some(view) = app.get_webview(&label) {
            let _ = view.set_position(rect.position());
            let _ = view.set_size(rect.size());
        }
    }
}
