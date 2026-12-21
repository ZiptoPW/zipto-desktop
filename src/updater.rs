use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::launcher::{self, Stage};

const LAUNCH_CHECK_TIMEOUT: Duration = Duration::from_secs(4);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
const PROGRESS_EVERY: Duration = Duration::from_millis(100);
const RECHECK: Duration = Duration::from_secs(30 * 60);
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(60);
const RECHECK_AFTER_MISSED_LAUNCH: Duration = Duration::from_secs(60);

static LAUNCH_CHECKED: AtomicBool = AtomicBool::new(false);
static LAUNCH_TASK: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub struct Pending(Mutex<Option<Update>>);

impl Pending {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

fn enabled() -> bool {
    (cfg!(windows) || std::env::var_os("APPIMAGE").is_some()) && !cfg!(debug_assertions)
}

pub fn startup(app: &AppHandle) {
    if !enabled() {
        launcher::checked(app);
        return;
    }
    let app = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let result = match app.updater_builder().timeout(LAUNCH_CHECK_TIMEOUT).build() {
            Ok(updater) => updater.check().await.ok(),
            Err(_) => None,
        };
        LAUNCH_CHECKED.store(result.is_some(), Ordering::Relaxed);
        match result.flatten() {
            Some(update) if launcher::active(&app) => install_on_launch(app, update).await,
            Some(update) => offer(&app, update),
            None => launcher::checked(&app),
        }
    });
    *LAUNCH_TASK.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
}

pub fn skip(app: &AppHandle) {
    if let Some(task) = LAUNCH_TASK.lock().unwrap_or_else(|e| e.into_inner()).take() {
        task.abort();
    }
    launcher::skipped(app);
}

async fn install_on_launch(app: AppHandle, mut update: Update) {
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let version = update.version.clone();
    launcher::set(&app, Stage::Downloading { version: version.clone(), done: 0, total: None });

    let progress_app = app.clone();
    let progress_version = version.clone();
    let mut done = 0u64;
    let mut last: Option<Instant> = None;
    let install_app = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                if last.is_some_and(|at| at.elapsed() < PROGRESS_EVERY) {
                    return;
                }
                last = Some(Instant::now());
                launcher::set(&progress_app, Stage::Downloading { version: progress_version.clone(), done, total });
            },
            move || launcher::set(&install_app, Stage::Installing { version }),
        )
        .await;
    match result {
        Ok(()) => app.restart(),
        Err(_) if launcher::active(&app) => launcher::set(&app, Stage::UpdateFailed),
        Err(_) => watch(app, RETRY_AFTER_FAILURE),
    }
}

pub fn start(app: &AppHandle) {
    if !enabled() || version(app).is_some() {
        return;
    }
    let missed = !LAUNCH_CHECKED.load(Ordering::Relaxed);
    watch(app.clone(), if missed { RECHECK_AFTER_MISSED_LAUNCH } else { RECHECK });
}

fn offer(app: &AppHandle, update: Update) {
    let version = update.version.clone();
    if let Some(mut pending) = app.try_state::<Pending>().and_then(|p| p.inner().0.lock().ok()) {
        *pending = Some(update);
    }
    let _ = app.emit("update-available", version);
}

fn watch(app: AppHandle, delay: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        loop {
            if let Some(update) = tauri::async_runtime::block_on(check(&app)) {
                offer(&app, update);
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
