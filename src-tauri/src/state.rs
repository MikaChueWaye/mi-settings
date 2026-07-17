//! Shared application state, the `Status` payload, and the status
//! build/emit helpers used by every mutation path.

use std::sync::mpsc::Sender;
use std::sync::Mutex;

use serde::Serialize;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;

use crate::power;
use crate::settings::Settings;

pub const LOCK_ERR: &str = "state mutex poisoned";

/// The single Rust <-> JS payload (camelCase on the wire).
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

/// All mutable app state, guarded by one mutex.
pub struct InnerState {
    pub smart_lid: bool,
    pub fallback_action: u32,
    pub external_displays: u32,
    pub caffeine: bool,
    /// Last lid action written by Smart Lid (None = nothing applied yet).
    pub last_applied: Option<u32>,
    pub caffeine_tx: Sender<bool>,
    pub tray_smart_lid: Option<CheckMenuItem<Wry>>,
    pub tray_caffeine: Option<CheckMenuItem<Wry>>,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
}

impl AppState {
    pub fn new(settings: Settings, external_displays: u32, caffeine_tx: Sender<bool>) -> Self {
        Self {
            inner: Mutex::new(InnerState {
                smart_lid: settings.smart_lid,
                fallback_action: settings.fallback_action,
                external_displays,
                caffeine: false,
                last_applied: None,
                caffeine_tx,
                tray_smart_lid: None,
                tray_caffeine: None,
            }),
        }
    }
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

    let (smart_item, caffeine_item) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        (inner.tray_smart_lid.clone(), inner.tray_caffeine.clone())
    };
    if let Some(item) = smart_item {
        if let Err(e) = item.set_checked(status.smart_lid) {
            eprintln!("mi-settings: tray Smart Lid sync failed: {e}");
        }
    }
    if let Some(item) = caffeine_item {
        if let Err(e) = item.set_checked(status.caffeine) {
            eprintln!("mi-settings: tray Caffeine sync failed: {e}");
        }
    }

    app.emit("status", status.clone())
        .map_err(|e| format!("failed to emit status event: {e}"))?;
    Ok(status)
}
