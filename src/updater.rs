use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const FIRST_CHECK: Duration = Duration::from_secs(8);
const RECHECK: Duration = Duration::from_secs(30 * 60);
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(60);

pub struct Pending(Mutex<Option<Update>>);

impl Pending {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

fn supported() -> bool {
    cfg!(windows) || std::env::var_os("APPIMAGE").is_some()
}

pub fn start(app: &AppHandle) {
    if !supported() || cfg!(debug_assertions) {
        return;
    }
    watch(app.clone(), FIRST_CHECK);
}

fn watch(app: AppHandle, delay: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        loop {
            if let Some(update) = tauri::async_runtime::block_on(check(&app)) {
                let version = update.version.clone();
                if let Some(mut pending) = app.try_state::<Pending>().and_then(|p| p.inner().0.lock().ok()) {
                    *pending = Some(update);
                }
                let _ = app.emit("update-available", version);
                return;
            }
            std::thread::sleep(RECHECK);
        }
    });
}

async fn check(app: &AppHandle) -> Option<Update> {
    app.updater().ok()?.check().await.ok().flatten()
}

pub fn version(app: &AppHandle) -> Option<String> {
    let pending = app.try_state::<Pending>()?;
    let pending = pending.inner().0.lock().ok()?;
    pending.as_ref().map(|update| update.version.clone())
}

pub fn install(app: &AppHandle) {
    let update = app.try_state::<Pending>().and_then(|p| p.inner().0.lock().ok().and_then(|mut pending| pending.take()));
    let Some(update) = update else { return };
    let app = app.clone();
    let _ = app.emit("update-installing", update.version.clone());
    tauri::async_runtime::spawn(async move {
        match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => app.restart(),
            Err(_) => {
                let _ = app.emit("update-failed", ());
                watch(app, RETRY_AFTER_FAILURE);
            }
        }
    });
}
