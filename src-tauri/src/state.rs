//! Shared application state, the `Status` / `BuiltinTweak` payloads, and
//! the build/emit helpers used by every mutation path.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use serde::Serialize;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;

use crate::appearance::Appearance;
use crate::power;
use crate::settings::{BuiltinConfig, Settings, BUILTIN_IDS};
use crate::tweaks::{CustomTweak, LastResult};

pub const LOCK_ERR: &str = "state mutex poisoned";

/// The v1 Rust <-> JS payload (camelCase on the wire).
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub external_displays: u32,
    pub lid_action_ac: u32,
    pub lid_action_dc: u32,
    pub smart_lid: bool,
    pub caffeine: bool,
    pub autostart: bool,
}

/// The v0.3 built-in tweak payload (DESIGN3 §A). Name/description/icon
/// are frontend constants; only live state travels.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinTweak {
    pub id: String,
    pub enabled: bool,
    pub pin_to_tray: bool,
    pub hotkey: Option<String>,
    pub last_result: Option<LastResult>,
}

/// All mutable app state, guarded by one mutex.
pub struct InnerState {
    pub smart_lid: bool,
    pub fallback_action: u32,
    pub external_displays: u32,
    pub caffeine: bool,
    /// Last lid action written by Smart Lid (None = nothing applied yet).
    pub last_applied: Option<u32>,
    pub caffeine_tx: Sender<bool>,
    /// Screen curtain: panel darkened; brightness to restore on toggle-off.
    pub screen_curtain: bool,
    pub prev_brightness: Option<u32>,
    /// Projection: last commanded topology (true = external-only).
    pub projection: bool,
    /// Per-built-in tray pin + hotkey, mirrored to settings.json.
    pub builtin_config: HashMap<String, BuiltinConfig>,
    /// Transient built-in outcomes (never persisted).
    pub builtin_results: HashMap<String, LastResult>,
    /// Custom tweaks, mirrored to tweaks.json (lastResult stays in-memory).
    pub tweaks: Vec<CustomTweak>,
    /// Armed rule id -> last observed trigger truth. Absent = not evaluated
    /// yet, so the next watcher tick applies the current side (this is how
    /// armed rules get applied once at startup).
    pub rule_states: HashMap<String, bool>,
    pub appearance: Appearance,
    /// Pinned built-in id -> tray check item (unpinned ids absent).
    pub tray_builtin_items: HashMap<String, CheckMenuItem<Wry>>,
    /// Pinned custom-tweak id -> tray check item.
    pub tray_tweak_items: HashMap<String, CheckMenuItem<Wry>>,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
}

impl AppState {
    pub fn new(
        settings: Settings,
        external_displays: u32,
        caffeine_tx: Sender<bool>,
        tweaks: Vec<CustomTweak>,
        appearance: Appearance,
    ) -> Self {
        Self {
            inner: Mutex::new(InnerState {
                smart_lid: settings.smart_lid,
                fallback_action: settings.fallback_action,
                external_displays,
                caffeine: false,
                last_applied: None,
                caffeine_tx,
                screen_curtain: false,
                prev_brightness: None,
                projection: false,
                builtin_config: settings.builtin_config,
                builtin_results: HashMap::new(),
                tweaks,
                rule_states: HashMap::new(),
                appearance,
                tray_builtin_items: HashMap::new(),
                tray_tweak_items: HashMap::new(),
            }),
        }
    }
}

/// Persistable snapshot of the settings held in state.
pub fn settings_snapshot(inner: &InnerState) -> Settings {
    Settings {
        smart_lid: inner.smart_lid,
        fallback_action: inner.fallback_action,
        builtin_config: inner.builtin_config.clone(),
    }
}

/// Current toggle state of a built-in.
pub fn builtin_enabled(inner: &InnerState, id: &str) -> bool {
    match id {
        "smart_lid" => inner.smart_lid,
        "caffeine" => inner.caffeine,
        "screen_curtain" => inner.screen_curtain,
        "projection" => inner.projection,
        _ => false,
    }
}

/// Build the `Vec<BuiltinTweak>` payload in display/tray order.
pub fn make_builtins(inner: &InnerState) -> Vec<BuiltinTweak> {
    BUILTIN_IDS
        .iter()
        .map(|id| {
            let config = inner.builtin_config.get(*id).cloned().unwrap_or_default();
            BuiltinTweak {
                id: (*id).to_string(),
                enabled: builtin_enabled(inner, id),
                pin_to_tray: config.pin_to_tray,
                hotkey: config.hotkey,
                last_result: inner.builtin_results.get(*id).cloned(),
            }
        })
        .collect()
}

/// Build a fresh `Status`: live lid actions from the Power API, cached
/// display count and toggles from state, autostart from the plugin.
pub fn make_status(app: &AppHandle) -> Result<Status, String> {
    let (lid_action_ac, lid_action_dc) = power::read_lid_actions()?;
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
    Ok(Status {
        external_displays: inner.external_displays,
        lid_action_ac,
        lid_action_dc,
        smart_lid: inner.smart_lid,
        caffeine: inner.caffeine,
        autostart,
    })
}

/// Build a fresh `Status`, re-sync the tray check items, emit the `status`
/// event, and return the payload. Call after every state mutation.
pub fn emit_status(app: &AppHandle) -> Result<Status, String> {
    let status = make_status(app)?;

    let items = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.tray_builtin_items.clone()
    };
    for (id, checked) in [("smart_lid", status.smart_lid), ("caffeine", status.caffeine)] {
        if let Some(item) = items.get(id) {
            if let Err(e) = item.set_checked(checked) {
                eprintln!("mi-settings: tray '{id}' sync failed: {e}");
            }
        }
    }

    app.emit("status", status.clone())
        .map_err(|e| format!("failed to emit status event: {e}"))?;
    Ok(status)
}

/// Snapshot the built-ins, re-sync their tray check items, emit the
/// `builtins` event, and return the list. Call after every built-in change.
pub fn emit_builtins(app: &AppHandle) -> Result<Vec<BuiltinTweak>, String> {
    let (list, items) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        (make_builtins(&inner), inner.tray_builtin_items.clone())
    };

    for builtin in &list {
        if let Some(item) = items.get(&builtin.id) {
            if let Err(e) = item.set_checked(builtin.enabled) {
                eprintln!("mi-settings: tray '{}' sync failed: {e}", builtin.id);
            }
        }
    }

    app.emit("builtins", list.clone())
        .map_err(|e| format!("failed to emit builtins event: {e}"))?;
    Ok(list)
}

/// Snapshot the tweak list (lastResult included), re-sync the pinned tray
/// check items, emit the `tweaks` event, and return the list. Call after
/// every tweak mutation, rule fire, or tray toggle.
pub fn emit_tweaks(app: &AppHandle) -> Result<Vec<CustomTweak>, String> {
    let (list, items) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        (inner.tweaks.clone(), inner.tray_tweak_items.clone())
    };

    for (id, item) in &items {
        if let Some(tweak) = list.iter().find(|t| &t.id == id) {
            if let Err(e) = item.set_checked(tweak.enabled) {
                eprintln!("mi-settings: tray tweak '{id}' sync failed: {e}");
            }
        }
    }

    app.emit("tweaks", list.clone())
        .map_err(|e| format!("failed to emit tweaks event: {e}"))?;
    Ok(list)
}
