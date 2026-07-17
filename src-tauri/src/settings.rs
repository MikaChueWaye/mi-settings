//! Plain-JSON persistence at `app_config_dir()/settings.json`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// The four built-in tweak ids, in display/tray order (DESIGN3 §A/§E).
pub const BUILTIN_IDS: [&str; 4] = ["smart_lid", "caffeine", "screen_curtain", "projection"];

/// Per-built-in tray pin + hotkey (DESIGN3 §D).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinConfig {
    #[serde(default = "default_true")]
    pub pin_to_tray: bool,
    #[serde(default)]
    pub hotkey: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for BuiltinConfig {
    fn default() -> Self {
        Self {
            pin_to_tray: true,
            hotkey: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub smart_lid: bool,
    #[serde(default = "default_fallback_action")]
    pub fallback_action: u32,
    /// v0.3: missing entries (v0.2 upgrade) default to pinned, no hotkey.
    #[serde(default)]
    pub builtin_config: HashMap<String, BuiltinConfig>,
}

fn default_fallback_action() -> u32 {
    1 // Sleep
}

impl Default for Settings {
    fn default() -> Self {
        let mut settings = Self {
            smart_lid: false,
            fallback_action: default_fallback_action(),
            builtin_config: HashMap::new(),
        };
        fill_missing_builtins(&mut settings);
        settings
    }
}

/// Ensure every built-in id has a config entry (v0.2 → v0.3 upgrade path).
fn fill_missing_builtins(settings: &mut Settings) {
    for id in BUILTIN_IDS {
        settings
            .builtin_config
            .entry(id.to_string())
            .or_default();
    }
}

fn file_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json"))
        .map_err(|e| format!("cannot resolve app config dir: {e}"))
}

/// Load settings; any failure falls back to defaults. Sanitizes the
/// fallback action into the valid 0..=3 range and fills missing
/// built-in config entries.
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
    fill_missing_builtins(&mut settings);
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
