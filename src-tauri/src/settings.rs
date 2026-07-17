//! Plain-JSON persistence at `app_config_dir()/settings.json`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub smart_lid: bool,
    #[serde(default = "default_fallback_action")]
    pub fallback_action: u32,
}

fn default_fallback_action() -> u32 {
    1 // Sleep
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            smart_lid: false,
            fallback_action: default_fallback_action(),
        }
    }
}

fn file_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json"))
        .map_err(|e| format!("cannot resolve app config dir: {e}"))
}

/// Load settings; any failure falls back to defaults. Sanitizes the
/// fallback action into the valid 0..=3 range.
pub fn load(app: &AppHandle) -> Settings {
    let Ok(path) = file_path(app) else {
        return Settings::default();
    };
    let mut settings = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    };
    if settings.fallback_action > 3 {
        settings.fallback_action = default_fallback_action();
    }
    settings
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = file_path(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("cannot serialize settings: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("cannot write settings.json: {e}"))
}
