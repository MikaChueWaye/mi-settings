//! Appearance model, appearance.json load/save, and live application
//! (window backdrop effects + tray icon).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::trayicon;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    #[default]
    Mica,
    Acrylic,
    Solid,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TrayIconCfg {
    #[default]
    Default,
    Dot {
        color: String,
    },
    Custom {
        path: String,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_bg_tint")]
    pub bg_tint: String,
    #[serde(default = "default_bg_opacity")]
    pub bg_opacity: f64,
    #[serde(default)]
    pub backdrop: Backdrop,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: u32,
    #[serde(default = "default_font_scale")]
    pub font_scale: f64,
    #[serde(default)]
    pub tray_icon: TrayIconCfg,
}

fn default_accent() -> String {
    "#7aa2ff".to_string()
}

fn default_bg_tint() -> String {
    "#0d0f14".to_string()
}

fn default_bg_opacity() -> f64 {
    0.72
}

fn default_corner_radius() -> u32 {
    12
}

fn default_font_scale() -> f64 {
    1.0
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: default_accent(),
            bg_tint: default_bg_tint(),
            bg_opacity: default_bg_opacity(),
            backdrop: Backdrop::default(),
            mode: Mode::default(),
            corner_radius: default_corner_radius(),
            font_scale: default_font_scale(),
            tray_icon: TrayIconCfg::default(),
        }
    }
}

/// Clamp numeric fields into their contract ranges (0.3–1.0 opacity,
/// 0–20 px radius, 0.85–1.25 font scale); non-finite numbers reset.
pub fn sanitize(mut appearance: Appearance) -> Appearance {
    if !appearance.bg_opacity.is_finite() {
        appearance.bg_opacity = default_bg_opacity();
    }
    appearance.bg_opacity = appearance.bg_opacity.clamp(0.3, 1.0);
    appearance.corner_radius = appearance.corner_radius.min(20);
    if !appearance.font_scale.is_finite() {
        appearance.font_scale = default_font_scale();
    }
    appearance.font_scale = appearance.font_scale.clamp(0.85, 1.25);
    appearance
}

fn file_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("appearance.json"))
        .map_err(|e| format!("cannot resolve app config dir: {e}"))
}

/// Load appearance.json; any failure falls back to defaults.
pub fn load(app: &AppHandle) -> Appearance {
    let Ok(path) = file_path(app) else {
        return Appearance::default();
    };
    let appearance = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Appearance::default(),
    };
    sanitize(appearance)
}

pub fn save(app: &AppHandle, appearance: &Appearance) -> Result<(), String> {
    let path = file_path(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(appearance)
        .map_err(|e| format!("cannot serialize appearance: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("cannot write appearance.json: {e}"))
}

/// Apply the backend-visible parts live: window backdrop effects and the
/// tray icon. Colors/radii/fonts are the frontend's job (CSS variables).
pub fn apply(app: &AppHandle, appearance: &Appearance) {
    if let Some(window) = app.get_webview_window("main") {
        let result = match appearance.backdrop {
            Backdrop::Mica => window.set_effects(
                tauri::window::EffectsBuilder::new()
                    .effect(tauri::window::Effect::Mica)
                    .build(),
            ),
            Backdrop::Acrylic => window.set_effects(
                tauri::window::EffectsBuilder::new()
                    .effect(tauri::window::Effect::Acrylic)
                    .build(),
            ),
            // Solid: clear the effects; the frontend renders an opaque bg.
            Backdrop::Solid => {
                window.set_effects(None::<tauri::utils::config::WindowEffectsConfig>)
            }
        };
        if let Err(e) = result {
            eprintln!("mi-settings: applying window backdrop failed: {e}");
        }
    }
    trayicon::apply(app, &appearance.tray_icon);
}
