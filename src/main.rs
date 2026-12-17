#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autofill;
mod browser_data;
mod discord_launch;
mod frames;
mod fullscreen;
mod layout;
mod menu;
mod presence;
mod settings;
mod stats;
mod tray;
mod updater;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use presence::{ClientPresence, Presence, Update};
use serde::Serialize;
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{
    AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, State, WebviewUrl,
    WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;
use url::Url;

const DEFAULT_URL: &str = "https://zipto.pw";
const PENDING_JOIN_FOR: Duration = Duration::from_secs(600);
const DEFAULT_DISCORD_CLIENT_ID: &str = "1582924140384493570";
const BRIDGE_JS: &str = include_str!("bridge.js");
const DISCORD_LOGIN_PATHS: &[&str] = &["/oauth2/authorize", "/api/oauth2/authorize", "/login", "/register"];
const ALLOWED_HOSTS: &[&str] = &["zipto.pw", "findretros.com"];
const THEME_KEYS: &[&str] = &[
    "background",
    "foreground",
    "navbar-bg",
    "nav-text-color",
    "border",
    "muted",
    "primary-color",
    "primary-text-color",
    "secondary-color",
    "card",
    "muted-foreground",
    "input",
    "primary-foreground",
    "destructive",
];

pub struct Home(pub Url);

#[derive(Default, Clone, Serialize)]
struct ContentState {
    path: String,
    title: String,
    loading: bool,
    theme: BTreeMap<String, String>,
}

struct Content(Mutex<ContentState>);

#[derive(Serialize)]
struct ShellInfo {
    state: ContentState,
    fullscreen: bool,
    maximized: bool,
    update: Option<String>,
}

fn dev_override(key: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(key).ok()
    } else {
        None
    }
}

fn site_url() -> Url {
    dev_override("ZIPTO_URL")
        .and_then(|u| Url::parse(&u).ok())
        .unwrap_or_else(|| Url::parse(DEFAULT_URL).expect("default url"))
}

fn discord_client_id() -> String {
    dev_override("ZIPTO_DISCORD_CLIENT_ID")
        .or_else(|| option_env!("ZIPTO_DISCORD_CLIENT_ID").map(String::from))
        .unwrap_or_else(|| DEFAULT_DISCORD_CLIENT_ID.into())
}

struct PendingJoin(Mutex<Option<(u64, Instant)>>);

fn open_room(app: &AppHandle, id: u64) {
    let home = app.state::<Home>().0.clone();
    let Ok(url) = home.join(&format!("/room/{id}")) else { return };
    if let Some(content) = app.get_webview(layout::CONTENT) {
        let _ = content.navigate(url);
    }
}

fn join_room(app: &AppHandle, secret: &str) {
    let Some(id) = secret.strip_prefix("room:").and_then(|id| id.parse::<u64>().ok()) else { return };
    if let Ok(mut pending) = app.state::<PendingJoin>().0.lock() {
        *pending = Some((id, Instant::now()));
    }
    show_main(app);
    open_room(app, id);
}

fn resume_join(app: &AppHandle, path: &str) {
    if path.starts_with("/room/") {
        if let Ok(mut pending) = app.state::<PendingJoin>().0.lock() {
            *pending = None;
        }
        return;
    }
    if path != "/me" {
        return;
    }
    let state = app.state::<PendingJoin>();
    let id = {
        let Ok(mut pending) = state.0.lock() else { return };
        match pending.take() {
            Some((id, at)) if at.elapsed() < PENDING_JOIN_FOR => id,
            _ => return,
        }
    };
    open_room(app, id);
}

fn is_discord_login(host: &str, path: &str) -> bool {
    matches!(host, "discord.com" | "www.discord.com" | "ptb.discord.com" | "canary.discord.com")
        && DISCORD_LOGIN_PATHS
            .iter()
            .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
}

const EXTERNAL_GAP: Duration = Duration::from_millis(1000);

static LAST_EXTERNAL: Mutex<Option<Instant>> = Mutex::new(None);

pub fn open_outside(app: &AppHandle, url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Ok(mut last) = LAST_EXTERNAL.lock() else { return false };
    if last.is_some_and(|at| at.elapsed() < EXTERNAL_GAP) {
        return false;
    }
    *last = Some(Instant::now());
    app.opener().open_url(url.as_str(), None::<&str>).is_ok()
}

pub(crate) fn is_internal_scheme(url: &Url) -> bool {
    matches!(url.scheme(), "about" | "blob")
}

pub(crate) fn stays_in_app(url: &Url, home: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = url.host_str() else { return false };
    if Some(host) == home.host_str() {
        return true;
    }
    if is_discord_login(host, url.path()) {
        return true;
    }
    ALLOWED_HOSTS
        .iter()
        .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}

fn safe_theme(theme: BTreeMap<String, String>) -> BTreeMap<String, String> {
    theme
        .into_iter()
        .filter(|(key, value)| {
            THEME_KEYS.contains(&key.as_str())
                && !value.is_empty()
                && value.len() <= 80
                && !value.contains([';', '{', '}', '<', '>', '"', '\\'])
                && !value.to_ascii_lowercase().contains("url(")
                && !value.to_ascii_lowercase().contains("image")
        })
        .map(|(key, value)| (key, value.trim().to_string()))
        .collect()
}

fn update_content(app: &AppHandle, change: impl FnOnce(&mut ContentState)) {
    let state = {
        let content = app.state::<Content>();
        let mut guard = content.0.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut guard);
        guard.clone()
    };
    let _ = app.emit_to(EventTarget::webview(layout::SHELL), "content-state", state);
}

pub(crate) fn emit_window_state(app: &AppHandle) {
    let Some(window) = app.get_window(layout::MAIN) else { return };
    let _ = app.emit_to(
        EventTarget::webview(layout::SHELL),
        "window-state",
        serde_json::json!({
            "fullscreen": window.is_fullscreen().unwrap_or(false) && !fullscreen::revealed(),
            "maximized": window.is_maximized().unwrap_or(false),
        }),
    );
}

#[tauri::command]
fn set_page(path: String, title: Option<String>, app: AppHandle, presence: State<'_, Presence>) {
    #[cfg(debug_assertions)]
    eprintln!("page: {path} ({title:?})");
    presence.send(Update::Page(path.clone()));
    resume_join(&app, &path);
    update_content(&app, |s| {
        s.path = path;
        s.title = title.unwrap_or_default();
    });
}

#[tauri::command]
fn set_theme(theme: BTreeMap<String, String>, app: AppHandle) {
    let theme = safe_theme(theme);
    #[cfg(debug_assertions)]
    eprintln!("theme: {theme:?}");
    update_content(&app, |s| s.theme = theme);
}

#[tauri::command]
fn set_client_presence(presence_data: Option<ClientPresence>, presence: State<'_, Presence>) {
    #[cfg(debug_assertions)]
    eprintln!("client: {presence_data:?}");
    presence.send(Update::Client(presence_data));
}

#[tauri::command]
fn open_external(url: String, app: AppHandle) -> Result<(), String> {
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
    if !open_outside(&app, &parsed) {
        return Err("link not opened".into());
    }
    Ok(())
}

#[tauri::command]
fn toggle_fullscreen(app: AppHandle) -> Result<bool, String> {
    fullscreen::toggle(&app)
}

#[tauri::command]
fn shell_info(app: AppHandle, content: State<'_, Content>) -> ShellInfo {
    let window = app.get_window(layout::MAIN);
    let flag = |f: fn(&tauri::Window) -> tauri::Result<bool>| {
        window.as_ref().and_then(|w| f(w).ok()).unwrap_or(false)
    };
    ShellInfo {
        state: content.0.lock().map(|s| s.clone()).unwrap_or_default(),
        fullscreen: flag(tauri::Window::is_fullscreen) && !fullscreen::revealed(),
        maximized: flag(tauri::Window::is_maximized),
        update: updater::version(&app),
    }
}

#[tauri::command]
fn shell_history(action: String, app: AppHandle) -> Result<(), String> {
    let script = match action.as_str() {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        _ => return Err("unknown action".into()),
    };
    let content = app.get_webview(layout::CONTENT).ok_or("no content")?;
    content.eval(script).map_err(|e| e.to_string())
}

#[tauri::command]
fn shell_settings_menu(right: f64, top: f64, app: AppHandle) {
    menu::open(&app, right, top);
}

pub fn current_theme(app: &AppHandle) -> BTreeMap<String, String> {
    app.state::<Content>()
        .0
        .lock()
        .map(|s| s.theme.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn shell_update(app: AppHandle) {
    updater::install(&app);
}

#[tauri::command]
fn shell_home(app: AppHandle, home: State<'_, Home>) -> Result<(), String> {
    let content = app.get_webview(layout::CONTENT).ok_or("no content")?;
    content.navigate(home.0.clone()).map_err(|e| e.to_string())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_window(layout::MAIN) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn main() {
    let home = site_url();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Home(home.clone()))
        .manage(Content(Mutex::new(ContentState::default())))
        .manage(PendingJoin(Mutex::new(None)))
        .manage(stats::Stats::new())
        .invoke_handler(tauri::generate_handler![
            set_page,
            set_theme,
            set_client_presence,
            open_external,
            toggle_fullscreen,
            shell_info,
            shell_history,
            shell_home,
            shell_update,
            shell_settings_menu,
            menu::menu_state,
            menu::menu_action,
            menu::menu_close,
            menu::menu_size,
            stats::menu_stats
        ])
        .setup(move |app| {
            let saved = settings::load(app.handle());
            let client_id = discord_client_id();
            discord_launch::register(&client_id);
            let join_handle = app.handle().clone();
            app.manage(Presence::start(
                Some(client_id),
                saved.discord_presence,
                Box::new(move |secret| join_room(&join_handle, &secret)),
            ));
            app.manage(menu::AppSettings(Mutex::new(saved.clone())));
            let window = WindowBuilder::new(app, layout::MAIN)
                .title("Zipto")
                .inner_size(1280.0, 800.0)
                .min_inner_size(960.0, 600.0)
                .theme(Some(tauri::Theme::Dark))
                .decorations(false)
                .shadow(true)
                .build()?;
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);

            window.add_child(
                WebviewBuilder::new(layout::SHELL, WebviewUrl::App("index.html".into())),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(size.width, size.height),
            )?;

            let nav_handle = app.handle().clone();
            let load_handle = app.handle().clone();
            let nav_home = home.clone();
            let window_handle = app.handle().clone();
            let window_home = home.clone();
            let content = WebviewBuilder::new(layout::CONTENT, WebviewUrl::External(home.clone()))
                .initialization_script(BRIDGE_JS)
                .on_navigation(move |url| {
                    if is_internal_scheme(url) || stays_in_app(url, &nav_home) {
                        return true;
                    }
                    open_outside(&nav_handle, url);
                    false
                })
                .on_new_window(move |url, _| {
                    if stays_in_app(&url, &window_home) {
                        if let Some(content) = window_handle.get_webview(layout::CONTENT) {
                            let _ = content.navigate(url);
                        }
                    } else {
                        open_outside(&window_handle, &url);
                    }
                    NewWindowResponse::Deny
                })
                .on_page_load(move |_, payload| {
                    let loading = matches!(payload.event(), PageLoadEvent::Started);
                    update_content(&load_handle, |s| s.loading = loading);
                });
            let (x, y, w, h) = layout::content_bounds(size.width, size.height, true);
            let content = window.add_child(content, LogicalPosition::new(x, y), LogicalSize::new(w, h))?;
            autofill::enable(&content);
            frames::guard(&content, app.handle().clone(), home.clone());
            fullscreen::hotkey(&content, app.handle().clone());
            fullscreen::watch_top_edge(app.handle().clone());
            if (saved.zoom - 1.0).abs() > f64::EPSILON {
                let _ = content.set_zoom(saved.zoom);
            }

            menu::create(&window)?;
            layout::apply(&window);
            tray::create(app.handle())?;
            updater::start(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(
                event,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            ) {
                layout::apply(window);
                menu::close(window.app_handle());
                emit_window_state(window.app_handle());
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Zipto");
}
