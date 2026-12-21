use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::window::{Color, WindowBuilder};
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, WebviewUrl};
use tauri_plugin_window_state::{StateFlags, WindowExt};

use crate::layout;

pub const LABEL: &str = "launcher";
pub const BACKGROUND: Color = Color(11, 11, 13, 255);
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 156.0;
const REVEAL_AFTER: Duration = Duration::from_millis(250);
const REPORT_GRACE: Duration = Duration::from_millis(1500);
const SHOW_ANYWAY_AFTER: Duration = Duration::from_millis(2000);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "stage", rename_all = "kebab-case")]
pub enum Stage {
    Checking,
    Connecting,
    Loading,
    Ready,
    Downloading { version: String, done: u64, total: Option<u64> },
    Installing { version: String },
    UpdateFailed,
    Failed,
}

#[derive(Default)]
struct Flow {
    checked: bool,
    updating: bool,
    started: bool,
    finished: bool,
    reported: bool,
    loaded: bool,
    failed: bool,
    done: bool,
    skipped: bool,
    stage: Option<Stage>,
}

impl Flow {
    fn derived(&self) -> Stage {
        if !self.checked {
            Stage::Checking
        } else if self.loaded {
            Stage::Ready
        } else if self.failed {
            Stage::Failed
        } else if self.started {
            Stage::Loading
        } else {
            Stage::Connecting
        }
    }
}

pub struct Launch(Mutex<Flow>, Mutex<()>);

impl Launch {
    pub fn new() -> Self {
        Self(Mutex::new(Flow::default()), Mutex::new(()))
    }
}

#[derive(Serialize)]
pub struct LauncherInfo {
    version: String,
    stage: Stage,
}

fn with<T>(app: &AppHandle, change: impl FnOnce(&mut Flow) -> T) -> T {
    let state = app.state::<Launch>();
    let mut flow = state.0.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut flow)
}

fn in_order<T>(app: &AppHandle, run: impl FnOnce() -> T) -> T {
    let state = app.state::<Launch>();
    let _order = state.1.lock().unwrap_or_else(|e| e.into_inner());
    run()
}

fn emit(app: &AppHandle, stage: &Stage) {
    #[cfg(debug_assertions)]
    eprintln!("launcher: {stage:?}");
    let _ = app.emit_to(EventTarget::webview(LABEL), "launcher-stage", stage);
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WindowBuilder::new(app, LABEL)
        .title("Zipto")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .shadow(true)
        .center()
        .theme(Some(tauri::Theme::Dark))
        .background_color(BACKGROUND)
        .visible(false)
        .build()?;
    window.add_child(
        crate::engine::bundled(app, LABEL.into(), WebviewUrl::App("launcher.html".into())).background_color(BACKGROUND),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(WIDTH, HEIGHT),
    )?;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_ANYWAY_AFTER);
        show(&app);
    });
    Ok(())
}

fn show(app: &AppHandle) {
    if !active(app) {
        return;
    }
    if let Some(window) = app.get_window(LABEL) {
        if !window.is_visible().unwrap_or(true) {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

pub fn active(app: &AppHandle) -> bool {
    app.try_state::<Launch>().is_some_and(|state| !state.0.lock().unwrap_or_else(|e| e.into_inner()).done)
}

pub fn focus(app: &AppHandle) {
    if let Some(window) = app.get_window(LABEL) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn refresh(app: &AppHandle) {
    let ready = in_order(app, || refresh_stage(app));
    if ready {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(REVEAL_AFTER);
            reveal(&app);
        });
    }
}

fn refresh_stage(app: &AppHandle) -> bool {
    let (stage, ready) = with(app, |flow| {
        if flow.done || flow.updating {
            return (None, false);
        }
        let stage = flow.derived();
        if flow.stage.as_ref() == Some(&stage) {
            return (None, false);
        }
        flow.stage = Some(stage.clone());
        let ready = stage == Stage::Ready;
        (Some(stage), ready)
    });
    if let Some(stage) = stage {
        emit(app, &stage);
    }
    ready
}

pub fn set(app: &AppHandle, stage: Stage) {
    in_order(app, || set_stage(app, stage));
}

fn set_stage(app: &AppHandle, stage: Stage) {
    let live = with(app, |flow| {
        if flow.skipped {
            return false;
        }
        flow.updating = true;
        flow.stage = Some(stage.clone());
        !flow.done
    });
    if live {
        emit(app, &stage);
    }
}

pub fn checked(app: &AppHandle) {
    with(app, |flow| {
        flow.checked = true;
        flow.updating = false;
    });
    refresh(app);
}

pub fn skipped(app: &AppHandle) {
    with(app, |flow| flow.skipped = true);
    checked(app);
}

pub fn page_started(app: &AppHandle) {
    with(app, |flow| {
        flow.started = true;
        flow.finished = false;
        flow.failed = false;
        if !flow.loaded {
            flow.reported = false;
        }
    });
    refresh(app);
}

pub fn page_reported(app: &AppHandle) {
    with(app, |flow| {
        flow.reported = true;
        if flow.finished {
            flow.loaded = true;
            flow.failed = false;
        }
    });
    refresh(app);
}

pub fn page_finished(app: &AppHandle) {
    let reported = with(app, |flow| {
        flow.finished = true;
        if flow.reported {
            flow.loaded = true;
        }
        flow.reported
    });
    if reported {
        refresh(app);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(REPORT_GRACE);
        with(&app, |flow| {
            if flow.finished && !flow.reported && !flow.loaded {
                flow.failed = true;
            }
        });
        refresh(&app);
    });
}

pub fn reveal(app: &AppHandle) {
    if !with(app, |flow| !std::mem::replace(&mut flow.done, true)) {
        return;
    }
    if let Some(window) = app.get_window(layout::MAIN) {
        if crate::menu::settings(app).start_fullscreen {
            let _ = window.set_fullscreen(true);
        } else {
            let _ = window.restore_state(StateFlags::MAXIMIZED);
        }
        layout::apply(&window);
        let _ = window.show();
        let _ = window.set_focus();
        crate::emit_window_state(app);
    }
    if let Some(launcher) = app.get_window(LABEL) {
        let _ = launcher.close();
    }
    crate::updater::start(app);
}

pub fn quit(app: &AppHandle) -> ! {
    app.cleanup_before_exit();
    std::process::exit(0)
}

fn retry(app: &AppHandle) {
    with(app, |flow| {
        flow.started = false;
        flow.finished = false;
        flow.failed = false;
        flow.stage = None;
    });
    refresh(app);
    let home = app.state::<crate::Home>().0.clone();
    if let Some(content) = app.get_webview(layout::CONTENT) {
        let _ = content.navigate(home);
    }
}

#[tauri::command]
pub fn launcher_state(app: AppHandle) -> LauncherInfo {
    #[cfg(debug_assertions)]
    eprintln!("launcher: state asked");
    show(&app);
    LauncherInfo {
        version: app.package_info().version.to_string(),
        stage: with(&app, |flow| flow.stage.clone().unwrap_or_else(|| flow.derived())),
    }
}

#[tauri::command]
pub fn launcher_action(action: String, app: AppHandle) {
    match action.as_str() {
        "open" => reveal(&app),
        "continue" => checked(&app),
        "retry" => retry(&app),
        "skip" => crate::updater::skip(&app),
        "quit" => quit(&app),
        _ => {}
    }
}
