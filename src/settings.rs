use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub const MAX_RADIUS: u8 = 16;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub bar: Option<String>,
    pub text: Option<String>,
    pub accent: Option<String>,
    pub border: Option<String>,
}

impl Colors {
    pub fn set(&mut self, key: &str, value: Option<String>) -> bool {
        let value = match value {
            Some(value) => match clean_color(&value) {
                Some(value) => Some(value),
                None => return false,
            },
            None => None,
        };
        let slot = match key {
            "bar" => &mut self.bar,
            "text" => &mut self.text,
            "accent" => &mut self.accent,
            "border" => &mut self.border,
            _ => return false,
        };
        *slot = value;
        true
    }

    fn cleaned(self) -> Self {
        let keep = |value: Option<String>| value.and_then(|value| clean_color(&value));
        Self { bar: keep(self.bar), text: keep(self.text), accent: keep(self.accent), border: keep(self.border) }
    }
}

pub fn clean_radius(value: u8) -> Option<u8> {
    (value <= MAX_RADIUS).then_some(value)
}

pub fn clean_color(value: &str) -> Option<String> {
    let hex = value.trim().strip_prefix('#')?;
    (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", hex.to_ascii_lowercase()))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub discord_presence: bool,
    pub zoom: f64,
    pub start_fullscreen: bool,
    pub colors: Colors,
    pub radius: Option<u8>,
    pub safe_rendering: bool,
    pub muted: bool,
}

#[derive(Clone, Serialize)]
pub struct Look {
    pub colors: Colors,
    pub radius: Option<u8>,
}

impl Settings {
    pub fn look(&self) -> Look {
        Look { colors: self.colors.clone(), radius: self.radius }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { discord_presence: true, zoom: 1.0, start_fullscreen: false, colors: Colors::default(), radius: None, safe_rendering: false, muted: false }
    }
}

const FILE: &str = "settings.json";

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(FILE))
}

#[cfg(target_os = "linux")]
pub fn safe_rendering(identifier: &str) -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    config
        .and_then(|dir| fs::read(dir.join(identifier).join(FILE)).ok())
        .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
        .is_some_and(|settings| settings.safe_rendering)
}

pub fn load(app: &AppHandle) -> Settings {
    path(app)
        .and_then(|p| fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
        .map(|mut settings| {
            settings.zoom = if settings.zoom.is_finite() { settings.zoom.clamp(0.5, 2.0) } else { 1.0 };
            settings.colors = settings.colors.cleaned();
            settings.radius = settings.radius.and_then(clean_radius);
            settings
        })
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, settings: &Settings) {
    let Some(path) = path(app) else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(settings) {
        let _ = fs::write(path, bytes);
    }
}
