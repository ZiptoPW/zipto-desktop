#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod install;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

use install::{Options, Step};

const APP_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.bin"));
const VERSION: &str = env!("ZIPTO_APP_VERSION");

struct Mode {
    uninstall: bool,
    dir: Mutex<PathBuf>,
    installed: Mutex<Option<PathBuf>>,
}

#[derive(Serialize)]
struct SetupInfo {
    mode: &'static str,
    version: &'static str,
    dir: String,
    size_mb: u64,
    upgrade: Option<String>,
}

#[derive(Clone, Serialize)]
struct Progress {
    percent: u32,
    label: String,
    done: Vec<String>,
}

#[derive(Clone, Serialize)]
struct Failure {
    message: String,
}

struct Args {
    silent: bool,
    restart: bool,
    uninstall: bool,
    app_args: Vec<String>,
}

fn parse_args() -> Args {
    let mut args = Args { silent: false, restart: false, uninstall: false, app_args: Vec::new() };
    let mut rest = std::env::args().skip(1);
    while let Some(arg) = rest.next() {
        match arg.to_ascii_uppercase().as_str() {
            "/S" | "/P" | "/UPDATE" => args.silent = true,
            "/R" => args.restart = true,
            "/UNINSTALL" => args.uninstall = true,
            "/ARGS" => {
                args.app_args = rest.collect();
                break;
            }
            _ => {}
        }
    }
    args
}

fn emit_step(app: &AppHandle, percent: u32, step: Step, done: &mut Vec<String>) {
    let _ = app.emit("setup-progress", Progress { percent, label: step.label().into(), done: done.clone() });
    done.push(step.label().into());
}

#[tauri::command]
fn setup_info(mode: State<'_, Mode>) -> SetupInfo {
    let dir = mode.dir.lock().map(|d| d.display().to_string()).unwrap_or_default();
    SetupInfo {
        mode: if mode.uninstall { "uninstall" } else { "install" },
        version: VERSION,
        dir,
        size_mb: (APP_BYTES.len() as u64).div_ceil(1024 * 1024),
        upgrade: install::installed_version(),
    }
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    let current = app.state::<Mode>().dir.lock().ok()?.clone();
    let picked = app.dialog().file().set_directory(&current).blocking_pick_folder()?;
    let mut path = picked.into_path().ok()?;
    if !path.ends_with("Zipto") {
        path.push("Zipto");
    }
    if let Ok(mut dir) = app.state::<Mode>().dir.lock() {
        *dir = path.clone();
    }
    Some(path.display().to_string())
}

static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn claim() -> bool {
    !BUSY.swap(true, std::sync::atomic::Ordering::SeqCst)
}

fn release() {
    BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn start_install(desktop: bool, start_menu: bool, app: AppHandle) {
    if !claim() {
        return;
    }
    let dir = app.state::<Mode>().dir.lock().map(|d| d.clone()).unwrap_or_default();
    std::thread::spawn(move || {
        let mut done = Vec::new();
        let options = Options { dir: dir.clone(), desktop, start_menu };
        let result = install::install(APP_BYTES, VERSION, &options, |percent, step| emit_step(&app, percent, step, &mut done));
        match result {
            Ok(exe) => {
                if let Ok(mut installed) = app.state::<Mode>().installed.lock() {
                    *installed = Some(exe);
                }
                let _ = app.emit("setup-progress", Progress { percent: 100, label: "Done".into(), done });
                let _ = app.emit("setup-done", ());
            }
            Err(message) => {
                let _ = app.emit("setup-failed", Failure { message });
            }
        }
        release();
    });
}

#[tauri::command]
fn start_uninstall(app: AppHandle) {
    if !claim() {
        return;
    }
    std::thread::spawn(move || {
        let mut done = Vec::new();
        match install::uninstall(|percent, step| emit_step(&app, percent, step, &mut done)) {
            Ok(()) => {
                let _ = app.emit("setup-progress", Progress { percent: 100, label: "Done".into(), done });
                let _ = app.emit("setup-done", ());
            }
            Err(message) => {
                let _ = app.emit("setup-failed", Failure { message });
            }
        }
        release();
    });
}

#[tauri::command]
fn finish(launch: bool, app: AppHandle) {
    if launch {
        if let Some(exe) = app.state::<Mode>().installed.lock().ok().and_then(|i| i.clone()) {
            install::launch(&exe, &[]);
        }
    }
    app.exit(0);
}

fn main() {
    let args = parse_args();

    if args.silent && !args.uninstall {
        let options = Options::update();
        let exe = install::install(APP_BYTES, VERSION, &options, |_, _| {}).unwrap_or_else(|_| options.dir.join("Zipto.exe"));
        if args.restart && exe.exists() {
            install::launch(&exe, &args.app_args);
        }
        return;
    }

    if args.uninstall && !install::running_from_temp() && install::relaunch_from_temp() {
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mode { uninstall: args.uninstall, dir: Mutex::new(install::current_dir()), installed: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![setup_info, pick_folder, start_install, start_uninstall, finish])
        .setup(|app| {
            let title = if app.state::<Mode>().uninstall { "Uninstall Zipto" } else { "Zipto Setup" };
            WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("index.html".into()))
                .title(title)
                .inner_size(640.0, 440.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .shadow(true)
                .center()
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Zipto Setup");
}
