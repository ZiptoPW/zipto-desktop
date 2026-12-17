use tauri::{LogicalPosition, LogicalSize, Manager, Runtime, Window};

pub const MAIN: &str = "main";
pub const SHELL: &str = "shell";
pub const CONTENT: &str = "content";

pub const TITLE_BAR: f64 = 40.0;

pub fn content_bounds(width: f64, height: f64, chrome: bool) -> (f64, f64, f64, f64) {
    if !chrome {
        return (0.0, 0.0, width, height);
    }
    (0.0, TITLE_BAR, width.max(1.0), (height - TITLE_BAR).max(1.0))
}

pub fn apply<R: Runtime>(window: &Window<R>) {
    let Ok(size) = window.inner_size() else { return };
    let Ok(scale) = window.scale_factor() else { return };
    let size = size.to_logical::<f64>(scale);
    let chrome = !window.is_fullscreen().unwrap_or(false) || crate::fullscreen::revealed();

    if let Some(shell) = window.app_handle().get_webview(SHELL) {
        let _ = shell.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = shell.set_size(LogicalSize::new(size.width, size.height));
    }

    if let Some(content) = window.app_handle().get_webview(CONTENT) {
        let (x, y, w, h) = content_bounds(size.width, size.height, chrome);
        let _ = content.set_position(LogicalPosition::new(x, y));
        let _ = content.set_size(LogicalSize::new(w, h));
    }
}
