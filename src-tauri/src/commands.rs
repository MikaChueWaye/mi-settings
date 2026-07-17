//! The five Tauri commands plus their shared core logic (`apply_*`),
//! which the tray menu handlers reuse so every entry point behaves the same.

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::settings::{self, Settings};
use crate::state::{self, AppState, Status, LOCK_ERR};
use crate::{display, power};

#[tauri::command]
pub fn get_status(app: AppHandle) -> Result<Status, String> {
    // Refresh the display count so the very first status is accurate.
    let external = display::count_external()?;
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.external_displays = external;
    }
    state::make_status(&app)
}

#[tauri::command]
pub fn set_smart_lid(app: AppHandle, enabled: bool) -> Result<Status, String> {
    apply_smart_lid(&app, enabled)
}

#[tauri::command]
pub fn set_lid_action(app: AppHandle, action: u32) -> Result<Status, String> {
    apply_lid_action(&app, action)
}

#[tauri::command]
pub fn set_caffeine(app: AppHandle, enabled: bool) -> Result<Status, String> {
    apply_caffeine(&app, enabled)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<Status, String> {
    apply_autostart(&app, enabled)
}

pub fn apply_smart_lid(app: &AppHandle, enabled: bool) -> Result<Status, String> {
    let external = display::count_external()?;
    let to_save;
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.external_displays = external;
        if enabled && !inner.smart_lid {
            let desired = if external > 0 { 0 } else { inner.fallback_action };
            if inner.last_applied != Some(desired) {
                power::write_lid_action(desired)?;
                inner.last_applied = Some(desired);
            }
            inner.smart_lid = true;
        } else if !enabled && inner.smart_lid {
            // Safety: hand the lid back to the fallback action.
            power::write_lid_action(inner.fallback_action)?;
            inner.last_applied = None;
            inner.smart_lid = false;
        }
        to_save = Settings {
            smart_lid: inner.smart_lid,
            fallback_action: inner.fallback_action,
        };
    }
    if let Err(e) = settings::save(app, &to_save) {
        eprintln!("mi-settings: failed to save settings: {e}");
    }
    state::emit_status(app)
}

pub fn apply_lid_action(app: &AppHandle, action: u32) -> Result<Status, String> {
    if action > 3 {
        return Err(format!("invalid lid action {action} (expected 0-3)"));
    }
    let mut to_save: Option<Settings> = None;
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        // No-op while Smart Lid owns the setting; still return fresh status.
        if !inner.smart_lid {
            power::write_lid_action(action)?;
            inner.fallback_action = action;
            to_save = Some(Settings {
                smart_lid: inner.smart_lid,
                fallback_action: inner.fallback_action,
            });
        }
    }
    if let Some(settings) = to_save {
        if let Err(e) = settings::save(app, &settings) {
            eprintln!("mi-settings: failed to save settings: {e}");
        }
    }
    state::emit_status(app)
}

pub fn apply_caffeine(app: &AppHandle, enabled: bool) -> Result<Status, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        if inner.caffeine != enabled {
            inner
                .caffeine_tx
                .send(enabled)
                .map_err(|_| "caffeine worker is unavailable".to_string())?;
            inner.caffeine = enabled;
        }
    }
    state::emit_status(app)
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<Status, String> {
    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|e| format!("autostart update failed: {e}"))?;
    state::emit_status(app)
}
