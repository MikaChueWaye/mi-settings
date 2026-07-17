//! Custom tweak data model ("Tweak Studio"): serde types, tweaks.json
//! load/save (lastResult is transient and stripped on save), validation,
//! id generation, and the script/registry apply dispatch.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{registry, script, triggers};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TweakKind {
    Script,
    Registry,
    Rule,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegRoot {
    #[serde(rename = "HKCU")]
    Hkcu,
    #[serde(rename = "HKLM")]
    Hklm,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegType {
    Dword,
    String,
}

/// Rule trigger (tagged by `type` on the wire).
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Trigger {
    ExternalDisplay,
    OnBattery,
    #[serde(rename_all = "camelCase")]
    ProcessRunning { process: String },
    #[serde(rename_all = "camelCase")]
    TimeWindow { start: String, end: String },
}

/// A rule's action: the same shape as a script or registry tweak,
/// tagged by `kind` on the wire.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TweakAction {
    #[serde(rename_all = "camelCase")]
    Script {
        #[serde(default)]
        on_script: String,
        #[serde(default)]
        off_script: String,
    },
    #[serde(rename_all = "camelCase")]
    Registry {
        reg_root: RegRoot,
        reg_path: String,
        reg_value_name: String,
        reg_type: RegType,
        #[serde(default)]
        on_data: String,
        #[serde(default)]
        off_data: String,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LastResult {
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTweak {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_icon_key")]
    pub icon: String,
    pub kind: TweakKind,
    #[serde(default)]
    pub pin_to_tray: bool,
    #[serde(default)]
    pub enabled: bool,
    /// Global hotkey, e.g. "Ctrl+Alt+D" (DESIGN3 §B). Persisted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,

    // kind == "script"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_script: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_script: Option<String>,

    // kind == "registry"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reg_root: Option<RegRoot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reg_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reg_value_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reg_type: Option<RegType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_data: Option<String>,

    // kind == "rule"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<TweakAction>,

    /// Transient execution outcome: present on the wire, NEVER persisted
    /// (stripped in `save`).
    #[serde(default)]
    pub last_result: Option<LastResult>,
}

fn default_icon_key() -> String {
    "sparkles".to_string()
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Backend-assigned tweak id: "tw_" + 12 hex chars (time + counter mix,
/// no extra dependency needed).
pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let count = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = nanos
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(count.wrapping_mul(0xD1B5_4A32_D192_ED03));
    format!("tw_{:012x}", mixed & 0xFFFF_FFFF_FFFF)
}

fn file_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("tweaks.json"))
        .map_err(|e| format!("cannot resolve app config dir: {e}"))
}

/// Load tweaks.json. Missing file -> empty list. Corrupted file -> renamed
/// to tweaks.json.bak, empty list, eprintln.
pub fn load(app: &AppHandle) -> Vec<CustomTweak> {
    let Ok(path) = file_path(app) else {
        return Vec::new();
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Vec::new(),
    };
    match serde_json::from_str::<Vec<CustomTweak>>(&text) {
        Ok(mut list) => {
            for tweak in &mut list {
                if tweak.id.trim().is_empty() {
                    tweak.id = new_id();
                }
                tweak.last_result = None;
            }
            list
        }
        Err(e) => {
            eprintln!("mi-settings: tweaks.json is corrupted ({e}); starting with an empty list");
            let backup = path.with_file_name("tweaks.json.bak");
            if let Err(re) = fs::rename(&path, &backup) {
                eprintln!("mi-settings: could not back up corrupted tweaks.json: {re}");
            }
            Vec::new()
        }
    }
}

/// Persist the list with every `lastResult` stripped (transient field).
pub fn save(app: &AppHandle, list: &[CustomTweak]) -> Result<(), String> {
    let path = file_path(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create config dir: {e}"))?;
    }
    let stripped: Vec<CustomTweak> = list
        .iter()
        .cloned()
        .map(|mut tweak| {
            tweak.last_result = None;
            tweak
        })
        .collect();
    let json = serde_json::to_string_pretty(&stripped)
        .map_err(|e| format!("cannot serialize tweaks: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("cannot write tweaks.json: {e}"))
}

/// Validation used by `upsert_tweak`: name non-empty and the kind's
/// fields coherent (including a rule's nested action).
pub fn validate(tweak: &CustomTweak) -> Result<(), String> {
    if tweak.name.trim().is_empty() {
        return Err("name must not be empty".to_string());
    }
    match tweak.kind {
        TweakKind::Script | TweakKind::Registry => validate_action(&effective_action(tweak)?),
        TweakKind::Rule => {
            let trigger = tweak
                .trigger
                .as_ref()
                .ok_or_else(|| "rule tweak needs a trigger".to_string())?;
            validate_trigger(trigger)?;
            let action = tweak
                .action
                .as_ref()
                .ok_or_else(|| "rule tweak needs an action".to_string())?;
            validate_action(action)
        }
    }
}

fn validate_trigger(trigger: &Trigger) -> Result<(), String> {
    match trigger {
        Trigger::ExternalDisplay | Trigger::OnBattery => Ok(()),
        Trigger::ProcessRunning { process } => {
            if process.trim().is_empty() {
                Err("process name must not be empty".to_string())
            } else {
                Ok(())
            }
        }
        Trigger::TimeWindow { start, end } => {
            triggers::parse_hhmm(start).map_err(|e| format!("start time: {e}"))?;
            triggers::parse_hhmm(end).map_err(|e| format!("end time: {e}"))?;
            Ok(())
        }
    }
}

fn validate_action(action: &TweakAction) -> Result<(), String> {
    match action {
        TweakAction::Script {
            on_script,
            off_script,
        } => {
            if on_script.trim().is_empty() && off_script.trim().is_empty() {
                Err("at least one of the ON/OFF scripts must not be empty".to_string())
            } else {
                Ok(())
            }
        }
        TweakAction::Registry {
            reg_path,
            reg_value_name,
            reg_type,
            on_data,
            off_data,
            ..
        } => {
            if reg_path.trim().is_empty() {
                return Err("registry path must not be empty".to_string());
            }
            if reg_value_name.trim().is_empty() {
                return Err("registry value name must not be empty".to_string());
            }
            if *reg_type == RegType::Dword {
                registry::parse_dword(on_data).map_err(|e| format!("ON data: {e}"))?;
                registry::parse_dword(off_data).map_err(|e| format!("OFF data: {e}"))?;
            }
            Ok(())
        }
    }
}

/// Normalize any tweak into the action to execute: script/registry tweaks
/// from their flat fields, rule tweaks from their nested `action`.
pub fn effective_action(tweak: &CustomTweak) -> Result<TweakAction, String> {
    match tweak.kind {
        TweakKind::Script => Ok(TweakAction::Script {
            on_script: tweak.on_script.clone().unwrap_or_default(),
            off_script: tweak.off_script.clone().unwrap_or_default(),
        }),
        TweakKind::Registry => Ok(TweakAction::Registry {
            reg_root: tweak
                .reg_root
                .ok_or_else(|| "registry tweak needs a root (HKCU/HKLM)".to_string())?,
            reg_path: tweak
                .reg_path
                .clone()
                .ok_or_else(|| "registry tweak needs a path".to_string())?,
            reg_value_name: tweak
                .reg_value_name
                .clone()
                .ok_or_else(|| "registry tweak needs a value name".to_string())?,
            reg_type: tweak
                .reg_type
                .ok_or_else(|| "registry tweak needs a value type".to_string())?,
            on_data: tweak.on_data.clone().unwrap_or_default(),
            off_data: tweak.off_data.clone().unwrap_or_default(),
        }),
        TweakKind::Rule => tweak
            .action
            .clone()
            .ok_or_else(|| "rule tweak has no action".to_string()),
    }
}

/// Execute one side of an action. `on == true` runs the ON side.
/// Returns a human-readable success message or the failure message.
/// NEVER call while holding the state mutex — scripts can take 30 s.
pub fn apply_action_side(action: &TweakAction, on: bool) -> Result<String, String> {
    match action {
        TweakAction::Script {
            on_script,
            off_script,
        } => script::run(if on { on_script } else { off_script }),
        TweakAction::Registry {
            reg_root,
            reg_path,
            reg_value_name,
            reg_type,
            on_data,
            off_data,
        } => registry::write_value(
            *reg_root,
            reg_path,
            reg_value_name,
            *reg_type,
            if on { on_data } else { off_data },
        ),
    }
}
