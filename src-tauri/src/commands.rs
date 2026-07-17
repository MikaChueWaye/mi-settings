//! All Tauri commands plus their shared core logic (`apply_*`), which the
//! tray menu handlers reuse so every entry point behaves the same.
//!
//! Lock discipline everywhere: the state mutex is never held across a
//! power write, registry write, or script execution — snapshot what the
//! I/O needs, drop the guard, do the I/O, re-lock to record the outcome.

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::appearance::{self, Appearance};
use crate::settings::{self, BuiltinConfig, BUILTIN_IDS};
use crate::state::{self, AppState, BuiltinTweak, Status, LOCK_ERR};
use crate::tweaks::{self, CustomTweak, LastResult, TweakKind};
use crate::{curtain, display, hotkeys, power, projection, tray, triggers};

// ---------------------------------------------------------------------------
// v1 commands (Smart Lid / lid action / Caffeine / autostart)
// ---------------------------------------------------------------------------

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

enum SmartLidPlan {
    Enable { write: Option<u32> },
    Disable { fallback: u32 },
    Noop,
}

pub fn apply_smart_lid(app: &AppHandle, enabled: bool) -> Result<Status, String> {
    let external = display::count_external()?;
    let state = app.state::<AppState>();

    // Decide under the lock, write the power setting outside it.
    let plan = {
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.external_displays = external;
        if enabled && !inner.smart_lid {
            let desired = if external > 0 { 0 } else { inner.fallback_action };
            SmartLidPlan::Enable {
                write: (inner.last_applied != Some(desired)).then_some(desired),
            }
        } else if !enabled && inner.smart_lid {
            SmartLidPlan::Disable {
                fallback: inner.fallback_action,
            }
        } else {
            SmartLidPlan::Noop
        }
    };

    let to_save = match plan {
        SmartLidPlan::Enable { write } => {
            if let Some(desired) = write {
                power::write_lid_action(desired)?;
            }
            let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            if let Some(desired) = write {
                inner.last_applied = Some(desired);
            }
            inner.smart_lid = true;
            Some(state::settings_snapshot(&inner))
        }
        SmartLidPlan::Disable { fallback } => {
            // Safety: hand the lid back to the fallback action.
            power::write_lid_action(fallback)?;
            let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            inner.last_applied = None;
            inner.smart_lid = false;
            Some(state::settings_snapshot(&inner))
        }
        SmartLidPlan::Noop => None,
    };

    if let Some(to_save) = to_save {
        if let Err(e) = settings::save(app, &to_save) {
            eprintln!("mi-settings: failed to save settings: {e}");
        }
    }
    let status = state::emit_status(app)?;
    let _ = state::emit_builtins(app);
    Ok(status)
}

pub fn apply_lid_action(app: &AppHandle, action: u32) -> Result<Status, String> {
    if action > 3 {
        return Err(format!("invalid lid action {action} (expected 0-3)"));
    }
    let state = app.state::<AppState>();
    // No-op while Smart Lid owns the setting; still return fresh status.
    let owned_by_user = {
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        !inner.smart_lid
    };
    if owned_by_user {
        power::write_lid_action(action)?;
        let mut to_save: Option<settings::Settings> = None;
        {
            let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            if !inner.smart_lid {
                inner.fallback_action = action;
                to_save = Some(state::settings_snapshot(&inner));
            }
        }
        if let Some(to_save) = to_save {
            if let Err(e) = settings::save(app, &to_save) {
                eprintln!("mi-settings: failed to save settings: {e}");
            }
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
    let status = state::emit_status(app)?;
    let _ = state::emit_builtins(app);
    Ok(status)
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

// ---------------------------------------------------------------------------
// v0.2 tweak commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_tweaks(app: AppHandle) -> Result<Vec<CustomTweak>, String> {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
    Ok(inner.tweaks.clone())
}

#[tauri::command]
pub fn upsert_tweak(app: AppHandle, tweak: CustomTweak) -> Result<Vec<CustomTweak>, String> {
    let mut tweak = tweak;
    tweaks::validate(&tweak)?;
    // Normalize + validate the hotkey before anything is persisted.
    tweak.hotkey = tweak.hotkey.filter(|h| !h.trim().is_empty());
    if let Some(hotkey) = tweak.hotkey.as_deref() {
        hotkeys::check_conflict(&app, &tweak.id, hotkey)?;
    }
    if tweak.id.trim().is_empty() {
        tweak.id = tweaks::new_id();
    }
    if tweak.icon.trim().is_empty() {
        tweak.icon = "sparkles".to_string();
    }
    tweak.last_result = None;

    let list = {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        let inner = &mut *inner;
        // The trigger/action may have changed: forget the rule's last truth
        // so the watcher re-evaluates and re-applies on its next tick
        // (upsert itself never runs scripts).
        inner.rule_states.remove(&tweak.id);
        if let Some(existing) = inner.tweaks.iter_mut().find(|t| t.id == tweak.id) {
            tweak.last_result = existing.last_result.clone();
            *existing = tweak;
        } else {
            inner.tweaks.push(tweak);
        }
        inner.tweaks.clone()
    };

    if let Err(e) = tweaks::save(&app, &list) {
        eprintln!("mi-settings: failed to save tweaks: {e}");
    }
    if let Err(e) = tray::rebuild_menu(&app) {
        eprintln!("mi-settings: tray menu rebuild failed: {e}");
    }
    hotkeys::resync(&app);
    state::emit_tweaks(&app)
}

#[tauri::command]
pub fn delete_tweak(app: AppHandle, id: String) -> Result<Vec<CustomTweak>, String> {
    let list = {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        let inner = &mut *inner;
        inner.tweaks.retain(|t| t.id != id);
        // Disarm: forget the rule state; disarming applies nothing.
        inner.rule_states.remove(&id);
        inner.tray_tweak_items.remove(&id);
        inner.tweaks.clone()
    };

    if let Err(e) = tweaks::save(&app, &list) {
        eprintln!("mi-settings: failed to save tweaks: {e}");
    }
    if let Err(e) = tray::rebuild_menu(&app) {
        eprintln!("mi-settings: tray menu rebuild failed: {e}");
    }
    hotkeys::resync(&app);
    state::emit_tweaks(&app)
}

/// Async on purpose: sync commands run on the main thread and a tweak can
/// execute a 30 s script. The blocking work runs on a worker thread.
#[tauri::command]
pub async fn set_tweak_enabled(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<Vec<CustomTweak>, String> {
    tauri::async_runtime::spawn_blocking(move || apply_tweak_enabled(&app, &id, enabled))
        .await
        .map_err(|e| format!("tweak worker failed: {e}"))?
}

/// Async for the same reason as `set_tweak_enabled` (Test can run 30 s).
#[tauri::command]
pub async fn test_tweak(tweak: CustomTweak, side: String) -> Result<String, String> {
    let on = match side.as_str() {
        "on" => true,
        "off" => false,
        _ => return Err(format!("invalid side '{side}' (expected \"on\" or \"off\")")),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let action = tweaks::effective_action(&tweak)?;
        tweaks::apply_action_side(&action, on)
    })
    .await
    .map_err(|e| format!("test worker failed: {e}"))?
}

/// Shared core for the `set_tweak_enabled` command and tray pinned-tweak
/// toggles. Applies the ON/OFF side (script/registry) or arms/disarms a
/// rule. On apply failure it returns Ok with `lastResult.ok = false` and
/// the toggle state unchanged (rollback), per the contract.
pub fn apply_tweak_enabled(
    app: &AppHandle,
    id: &str,
    enabled: bool,
) -> Result<Vec<CustomTweak>, String> {
    let state = app.state::<AppState>();

    // Snapshot what the apply needs, then drop the guard: the script can
    // take 30 s and the UI must stay responsive.
    let (kind, action, trigger, current) = {
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        let tweak = inner
            .tweaks
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("unknown tweak id '{id}'"))?;
        (
            tweak.kind,
            tweaks::effective_action(tweak),
            tweak.trigger.clone(),
            tweak.enabled,
        )
    };
    if current == enabled {
        return state::emit_tweaks(app); // idempotent; re-syncs tray/UI
    }

    let mut save_needed = false;
    match kind {
        TweakKind::Script | TweakKind::Registry => {
            let action = action?;
            let result = tweaks::apply_action_side(&action, enabled);
            let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            if let Some(tweak) = inner.tweaks.iter_mut().find(|t| t.id == id) {
                match result {
                    Ok(message) => {
                        tweak.enabled = enabled;
                        tweak.last_result = Some(LastResult { ok: true, message });
                        save_needed = true;
                    }
                    Err(message) => {
                        // Apply failed: roll back (leave `enabled` untouched).
                        tweak.last_result = Some(LastResult { ok: false, message });
                    }
                }
            }
        }
        TweakKind::Rule => {
            if enabled {
                // Arming: evaluate once and apply the current side now
                // (same initial enforcement as Smart Lid).
                let action = action?;
                let trigger = trigger.ok_or_else(|| "rule tweak has no trigger".to_string())?;
                let outcome = triggers::evaluate(&trigger).and_then(|truth| {
                    tweaks::apply_action_side(&action, truth).map(|message| (truth, message))
                });
                let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
                let inner = &mut *inner;
                match outcome {
                    Ok((truth, message)) => {
                        inner.rule_states.insert(id.to_string(), truth);
                        if let Some(tweak) = inner.tweaks.iter_mut().find(|t| t.id == id) {
                            tweak.enabled = true;
                            tweak.last_result = Some(LastResult { ok: true, message });
                        }
                        save_needed = true;
                    }
                    Err(message) => {
                        if let Some(tweak) = inner.tweaks.iter_mut().find(|t| t.id == id) {
                            tweak.last_result = Some(LastResult { ok: false, message });
                        }
                    }
                }
            } else {
                // Disarming applies nothing.
                let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
                let inner = &mut *inner;
                inner.rule_states.remove(id);
                if let Some(tweak) = inner.tweaks.iter_mut().find(|t| t.id == id) {
                    if tweak.enabled {
                        tweak.enabled = false;
                        save_needed = true;
                    }
                }
            }
        }
    }

    if save_needed {
        let list = {
            let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            inner.tweaks.clone()
        };
        if let Err(e) = tweaks::save(app, &list) {
            eprintln!("mi-settings: failed to save tweaks: {e}");
        }
    }
    state::emit_tweaks(app)
}

// ---------------------------------------------------------------------------
// v0.3 built-in tweak commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_builtins(app: AppHandle) -> Result<Vec<BuiltinTweak>, String> {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
    Ok(state::make_builtins(&inner))
}

/// Async on purpose: the curtain runs 5 s scripts and Smart Lid writes
/// power settings — never on the main thread.
#[tauri::command]
pub async fn set_builtin_enabled(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<Vec<BuiltinTweak>, String> {
    tauri::async_runtime::spawn_blocking(move || apply_builtin_enabled(&app, &id, enabled))
        .await
        .map_err(|e| format!("builtin worker failed: {e}"))?
}

#[tauri::command]
pub fn configure_builtin(
    app: AppHandle,
    id: String,
    pin_to_tray: bool,
    hotkey: Option<String>,
) -> Result<Vec<BuiltinTweak>, String> {
    if !BUILTIN_IDS.contains(&id.as_str()) {
        return Err(format!("unknown builtin id '{id}'"));
    }
    let hotkey = hotkey.filter(|h| !h.trim().is_empty());
    if let Some(hotkey) = hotkey.as_deref() {
        hotkeys::check_conflict(&app, &id, hotkey)?;
    }

    let to_save = {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner
            .builtin_config
            .insert(id.clone(), BuiltinConfig { pin_to_tray, hotkey });
        state::settings_snapshot(&inner)
    };
    if let Err(e) = settings::save(&app, &to_save) {
        eprintln!("mi-settings: failed to save settings: {e}");
    }
    if let Err(e) = tray::rebuild_menu(&app) {
        eprintln!("mi-settings: tray menu rebuild failed: {e}");
    }
    hotkeys::resync(&app);
    state::emit_builtins(&app)
}

/// Shared core for the `set_builtin_enabled` command, the tray menu, and
/// global hotkeys. Smart Lid and Caffeine route through their existing v1
/// cores (one code path); the curtain and projection are handled here with
/// the usual snapshot -> I/O -> re-lock discipline. Apply failures return
/// Ok with `lastResult.ok = false` and the toggle unchanged.
pub fn apply_builtin_enabled(
    app: &AppHandle,
    id: &str,
    enabled: bool,
) -> Result<Vec<BuiltinTweak>, String> {
    match id {
        "smart_lid" => {
            apply_smart_lid(app, enabled)?; // emits status + builtins
        }
        "caffeine" => {
            apply_caffeine(app, enabled)?; // emits status + builtins
        }
        "screen_curtain" => return apply_curtain(app, enabled),
        "projection" => return apply_projection(app, enabled),
        _ => return Err(format!("unknown builtin id '{id}'")),
    }
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
    Ok(state::make_builtins(&inner))
}

fn apply_curtain(app: &AppHandle, enabled: bool) -> Result<Vec<BuiltinTweak>, String> {
    let state = app.state::<AppState>();
    let current = {
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.screen_curtain
    };
    if current == enabled {
        return state::emit_builtins(app); // idempotent; re-syncs tray/UI
    }

    if enabled {
        // Remember what to restore, then darken — all outside the lock.
        let previous = curtain::read_brightness().ok();
        let result = curtain::set_brightness(0);
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        match result {
            Ok(()) => {
                inner.screen_curtain = true;
                if previous.is_some() {
                    inner.prev_brightness = previous;
                }
                let message = match previous {
                    Some(level) => format!("panel dark (was {level}%)"),
                    None => "panel dark".to_string(),
                };
                inner
                    .builtin_results
                    .insert(id_key(), LastResult { ok: true, message });
            }
            Err(message) => {
                inner
                    .builtin_results
                    .insert(id_key(), LastResult { ok: false, message });
            }
        }
    } else {
        let restore = {
            let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
            inner.prev_brightness.unwrap_or(curtain::DEFAULT_RESTORE)
        };
        let result = curtain::set_brightness(restore);
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        match result {
            Ok(()) => {
                inner.screen_curtain = false;
                inner.prev_brightness = None;
                inner.builtin_results.insert(
                    id_key(),
                    LastResult {
                        ok: true,
                        message: format!("brightness restored to {restore}%"),
                    },
                );
            }
            Err(message) => {
                inner
                    .builtin_results
                    .insert(id_key(), LastResult { ok: false, message });
            }
        }
    }
    return state::emit_builtins(app);

    fn id_key() -> String {
        "screen_curtain".to_string()
    }
}

fn apply_projection(app: &AppHandle, enabled: bool) -> Result<Vec<BuiltinTweak>, String> {
    let state = app.state::<AppState>();
    let current = {
        let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.projection
    };
    if current == enabled {
        return state::emit_builtins(app);
    }

    // Topology switch outside the lock.
    let result = projection::set_external_only(enabled);
    {
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        match result {
            Ok(()) => {
                inner.projection = enabled;
                inner.builtin_results.insert(
                    "projection".to_string(),
                    LastResult {
                        ok: true,
                        message: if enabled {
                            "external display only".to_string()
                        } else {
                            "back to Duplicate".to_string()
                        },
                    },
                );
            }
            Err(message) => {
                inner
                    .builtin_results
                    .insert("projection".to_string(), LastResult { ok: false, message });
            }
        }
    }
    state::emit_builtins(app)
}

// ---------------------------------------------------------------------------
// v0.2 appearance commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_appearance(app: AppHandle) -> Result<Appearance, String> {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
    Ok(inner.appearance.clone())
}

#[tauri::command]
pub fn set_appearance(app: AppHandle, appearance: Appearance) -> Result<Appearance, String> {
    let appearance = appearance::sanitize(appearance);
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().map_err(|_| LOCK_ERR.to_string())?;
        inner.appearance = appearance.clone();
    }
    if let Err(e) = appearance::save(&app, &appearance) {
        eprintln!("mi-settings: failed to save appearance: {e}");
    }
    // Live-apply outside the lock (backdrop effects + tray icon).
    appearance::apply(&app, &appearance);
    Ok(appearance)
}
