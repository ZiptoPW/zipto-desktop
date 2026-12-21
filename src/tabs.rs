use std::sync::Mutex;

use serde::Serialize;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewUrl};
use url::Url;

use crate::layout;

const MAX_TABS: usize = 8;
const LABEL_PREFIX: &str = "tab-";
const TITLE_MAX: usize = 120;

#[derive(Clone, Serialize)]
pub struct Tab {
    id: u32,
    title: String,
    loading: bool,
    #[serde(skip)]
    url: Url,
}

#[derive(Default)]
struct List {
    tabs: Vec<Tab>,
    active: Option<u32>,
    next: u32,
}

pub struct Tabs(Mutex<List>);

impl Tabs {
    pub fn new() -> Self {
        Self(Mutex::new(List::default()))
    }
}

#[derive(Clone, Serialize)]
pub struct TabsState {
    active: Option<u32>,
    tabs: Vec<Tab>,
}

fn label(id: u32) -> String {
    format!("{LABEL_PREFIX}{id}")
}

fn list(app: &AppHandle) -> std::sync::MutexGuard<'_, List> {
    app.state::<Tabs>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn labels(app: &AppHandle) -> Vec<String> {
    list(app).tabs.iter().map(|tab| label(tab.id)).collect()
}

pub fn state(app: &AppHandle) -> TabsState {
    let list = list(app);
    TabsState { active: list.active, tabs: list.tabs.clone() }
}

pub fn active_label(app: &AppHandle) -> String {
    list(app).active.map(label).unwrap_or_else(|| layout::CONTENT.into())
}

fn emit(app: &AppHandle) {
    let _ = app.emit_to(EventTarget::webview(layout::SHELL), "tabs-state", state(app));
}

fn show(app: &AppHandle) {
    let (active, ids) = {
        let list = list(app);
        (list.active, list.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>())
    };
    if let Some(id) = active {
        if let Some(view) = app.get_webview(&label(id)) {
            let _ = view.show();
            let _ = view.set_focus();
        }
    }
    for id in ids.into_iter().filter(|id| Some(*id) != active) {
        if let Some(view) = app.get_webview(&label(id)) {
            let _ = view.hide();
        }
    }
    if active.is_none() {
        if let Some(content) = app.get_webview(layout::CONTENT) {
            let _ = content.set_focus();
        }
    }
    emit(app);
}

fn update(app: &AppHandle, id: u32, change: impl FnOnce(&mut Tab)) {
    {
        let mut list = list(app);
        let Some(tab) = list.tabs.iter_mut().find(|tab| tab.id == id) else { return };
        change(tab);
    }
    emit(app);
}

pub fn open_link(app: &AppHandle, url: Url) {
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || open(&app, url));
}

fn oldest(app: &AppHandle) -> Option<u32> {
    let list = list(app);
    if list.tabs.len() < MAX_TABS {
        return None;
    }
    list.tabs.iter().map(|tab| tab.id).find(|id| Some(*id) != list.active)
}

fn open(app: &AppHandle, url: Url) {
    if let Some(id) = oldest(app) {
        if remove(app, id) {
            if let Some(view) = app.get_webview(&label(id)) {
                let _ = view.close();
            }
        }
    }
    let id = {
        let mut list = list(app);
        if let Some(existing) = list.tabs.iter().find(|tab| tab.url == url).map(|tab| tab.id) {
            list.active = Some(existing);
            None
        } else {
            list.next += 1;
            let id = list.next;
            let title = url.host_str().unwrap_or("Tab").to_string();
            list.tabs.push(Tab { id, title, loading: true, url: url.clone() });
            list.active = Some(id);
            Some(id)
        }
    };
    let Some(id) = id else {
        show(app);
        return;
    };
    if build(app, id, url).is_err() {
        remove(app, id);
        show(app);
        return;
    }
    crate::tip::rebuild(app);
    crate::menu::rebuild(app);
    show(app);
}

fn build(app: &AppHandle, id: u32, url: Url) -> tauri::Result<()> {
    let window = app.get_window(layout::MAIN).ok_or(tauri::Error::WindowNotFound)?;
    let rect = layout::content_rect(&window).ok_or(tauri::Error::WindowNotFound)?;
    let window_app = app.clone();
    let title_app = app.clone();
    let load_app = app.clone();
    let builder = crate::engine::builder(label(id), WebviewUrl::External(url))
        .on_navigation(|url| matches!(url.scheme(), "http" | "https" | "about" | "blob" | "data"))
        .on_new_window(move |url, _| {
            open_link(&window_app, url);
            NewWindowResponse::Deny
        })
        .on_document_title_changed(move |_, title| {
            let title: String = title.trim().chars().take(TITLE_MAX).collect();
            if !title.is_empty() {
                update(&title_app, id, |tab| tab.title = title);
            }
        })
        .on_page_load(move |view, payload| {
            let loading = matches!(payload.event(), PageLoadEvent::Started);
            let url = view.url().ok();
            update(&load_app, id, |tab| {
                tab.loading = loading;
                if let Some(url) = url {
                    tab.url = url;
                }
            });
        });
    let view = window.add_child(builder, rect.position(), rect.size())?;
    crate::engine::tune(&view);
    let settings = crate::menu::settings(app);
    if settings.muted {
        crate::audio::set_muted(&view, true);
    }
    let zoom = settings.zoom;
    if (zoom - 1.0).abs() > f64::EPSILON {
        let _ = view.set_zoom(zoom);
    }
    Ok(())
}

fn remove(app: &AppHandle, id: u32) -> bool {
    let mut list = list(app);
    let before = list.tabs.len();
    list.tabs.retain(|tab| tab.id != id);
    if list.active == Some(id) {
        list.active = list.tabs.last().map(|tab| tab.id);
    }
    list.tabs.len() != before
}

pub fn close(app: &AppHandle, id: u32) {
    if !remove(app, id) {
        return;
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.close();
    }
    show(app);
}

pub fn select(app: &AppHandle, id: Option<u32>) {
    {
        let mut list = list(app);
        if id.is_some_and(|id| !list.tabs.iter().any(|tab| tab.id == id)) {
            return;
        }
        list.active = id;
    }
    show(app);
}

#[tauri::command]
pub fn tab_select(id: Option<u32>, app: AppHandle) {
    select(&app, id);
}

#[tauri::command]
pub fn tab_close(id: u32, app: AppHandle) {
    close(&app, id);
}
