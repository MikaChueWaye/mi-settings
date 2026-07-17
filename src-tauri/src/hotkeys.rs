//! Global hotkeys: parse "Ctrl+Alt+D"-style chords, resync the full set
//! (built-ins + custom tweaks) after any change, and route fires through
//! the exact same core fns as the tray menu.
//!
//! The parser is deliberately our own (explicit Modifiers + Code mapping)
//! so the accepted format is identical to what the frontend HotkeyField
//! produces — no dependence on upstream FromStr quirks.

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::commands;
use crate::settings::BUILTIN_IDS;
use crate::state::{self, AppState};

#[derive(Clone)]
enum Target {
    Builtin(String),
    Custom(String),
}

/// Parse "Ctrl+Alt+D" (per DESIGN3 §B): 1+ modifiers, exactly one key
/// (letter, digit, or F1–F12).
pub fn parse(hotkey: &str) -> Result<Shortcut, String> {
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;
    for part in hotkey.split('+') {
        let token = part.trim().to_ascii_lowercase();
        match token.as_str() {
            "" => return Err("empty part in hotkey".to_string()),
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "super" | "win" | "meta" => mods |= Modifiers::SUPER,
            other => {
                let parsed = key_code(other)
                    .ok_or_else(|| format!("unsupported key '{}' in hotkey", part.trim()))?;
                if code.replace(parsed).is_some() {
                    return Err("hotkey must contain exactly one non-modifier key".to_string());
                }
            }
        }
    }
    let code = code.ok_or_else(|| "hotkey needs a key (e.g. Ctrl+Alt+D)".to_string())?;
    if mods.is_empty() {
        return Err("hotkey needs at least one modifier (Ctrl/Alt/Shift/Super)".to_string());
    }
    Ok(Shortcut::new(Some(mods), code))
}

fn key_code(token: &str) -> Option<Code> {
    Some(match token {
        "a" => Code::KeyA,
        "b" => Code::KeyB,
        "c" => Code::KeyC,
        "d" => Code::KeyD,
        "e" => Code::KeyE,
        "f" => Code::KeyF,
        "g" => Code::KeyG,
        "h" => Code::KeyH,
        "i" => Code::KeyI,
        "j" => Code::KeyJ,
        "k" => Code::KeyK,
        "l" => Code::KeyL,
        "m" => Code::KeyM,
        "n" => Code::KeyN,
        "o" => Code::KeyO,
        "p" => Code::KeyP,
        "q" => Code::KeyQ,
        "r" => Code::KeyR,
        "s" => Code::KeyS,
        "t" => Code::KeyT,
        "u" => Code::KeyU,
        "v" => Code::KeyV,
        "w" => Code::KeyW,
        "x" => Code::KeyX,
        "y" => Code::KeyY,
        "z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        _ => return None,
    })
}

/// Validate a proposed hotkey for `owner_id` against every other configured
/// hotkey (built-ins + custom tweaks). Err names the collision.
pub fn check_conflict(app: &AppHandle, owner_id: &str, hotkey: &str) -> Result<(), String> {
    let proposed = parse(hotkey)?;
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| state::LOCK_ERR.to_string())?;
    for id in BUILTIN_IDS {
        if id == owner_id {
            continue;
        }
        if let Some(other) = inner.builtin_config.get(id).and_then(|c| c.hotkey.as_deref()) {
            if parse(other).map(|s| s == proposed).unwrap_or(false) {
                return Err(format!("hotkey already used by {}", crate::tray::builtin_label(id)));
            }
        }
    }
    for tweak in &inner.tweaks {
        if tweak.id == owner_id {
            continue;
        }
        if let Some(other) = tweak.hotkey.as_deref() {
            if parse(other).map(|s| s == proposed).unwrap_or(false) {
                return Err(format!("hotkey already used by '{}'", tweak.name));
            }
        }
    }
    Ok(())
}

/// Drop every registration and re-register the current set. Call at
/// startup and after any mutation that can touch a hotkey. Per-shortcut
/// failures (e.g. taken by another app) are non-fatal.
pub fn resync(app: &AppHandle) {
    let shortcuts = app.global_shortcut();
    if let Err(e) = shortcuts.unregister_all() {
        eprintln!("mi-settings hotkeys: unregister_all failed: {e}");
    }

    let entries: Vec<(Target, String)> = {
        let state = app.state::<AppState>();
        let Ok(inner) = state.inner.lock() else {
            return;
        };
        let mut entries = Vec::new();
        for id in BUILTIN_IDS {
            if let Some(hotkey) = inner.builtin_config.get(id).and_then(|c| c.hotkey.clone()) {
                entries.push((Target::Builtin(id.to_string()), hotkey));
            }
        }
        for tweak in &inner.tweaks {
            if let Some(hotkey) = tweak.hotkey.clone().filter(|h| !h.trim().is_empty()) {
                entries.push((Target::Custom(tweak.id.clone()), hotkey));
            }
        }
        entries
    };

    for (target, hotkey) in entries {
        let shortcut = match parse(&hotkey) {
            Ok(shortcut) => shortcut,
            Err(e) => {
                eprintln!("mi-settings hotkeys: stored hotkey '{hotkey}' is invalid: {e}");
                continue;
            }
        };
        let handler_target = target.clone();
        let registered = shortcuts.on_shortcut(shortcut, move |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                fire(app, &handler_target);
            }
        });
        if let Err(e) = registered {
            eprintln!("mi-settings hotkeys: registering '{hotkey}' failed: {e}");
        }
    }
}

/// Toggle the target through the same cores as the tray. Spawned: a
/// custom tweak can run a 30 s script and the curtain runs 5 s scripts —
/// never block the hotkey handler.
fn fire(app: &AppHandle, target: &Target) {
    let app = app.clone();
    let target = target.clone();
    std::thread::spawn(move || match target {
        Target::Builtin(id) => {
            let current = {
                let state = app.state::<AppState>();
                state
                    .inner
                    .lock()
                    .map(|inner| state::builtin_enabled(&inner, &id))
                    .unwrap_or(false)
            };
            if let Err(e) = commands::apply_builtin_enabled(&app, &id, !current) {
                eprintln!("mi-settings hotkeys: builtin '{id}' toggle failed: {e}");
            }
            let _ = state::emit_builtins(&app);
        }
        Target::Custom(id) => {
            let current = {
                let state = app.state::<AppState>();
                state
                    .inner
                    .lock()
                    .ok()
                    .and_then(|inner| inner.tweaks.iter().find(|t| t.id == id).map(|t| t.enabled))
                    .unwrap_or(false)
            };
            if let Err(e) = commands::apply_tweak_enabled(&app, &id, !current) {
                eprintln!("mi-settings hotkeys: tweak '{id}' toggle failed: {e}");
                let _ = state::emit_tweaks(&app);
            }
        }
    });
}
