//! The 3-second rule engine. Every tick it (a) keeps the cached
//! external-display count fresh and enforces Smart Lid (unchanged v1
//! semantics), and (b) evaluates every armed rule tweak and applies its
//! action's ON/OFF side when the trigger truth changes.
//!
//! A rule with no recorded state yet (just armed, or armed at startup) is
//! treated as "changed", so its current side is applied on the next tick —
//! this is the Smart-Lid-style initial enforcement for rules.
//!
//! Lock discipline: the state mutex is NEVER held across a power write or
//! a script/registry execution — snapshot, drop, do I/O, re-lock to record.

use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::state::{self, AppState};
use crate::tweaks::{self, LastResult, Trigger, TweakAction, TweakKind};
use crate::{display, power, triggers};

const POLL_INTERVAL: Duration = Duration::from_secs(3);

pub fn spawn(app: AppHandle) {
    thread::spawn(move || loop {
        tick(&app);
        thread::sleep(POLL_INTERVAL);
    });
}

fn tick(app: &AppHandle) {
    let external = match display::count_external() {
        Ok(count) => Some(count),
        Err(e) => {
            eprintln!("mi-settings watcher: display detection failed: {e}");
            None
        }
    };

    let status_changed = smart_lid_pass(app, external);
    let tweaks_changed = rules_pass(app, external);

    if status_changed {
        if let Err(e) = state::emit_status(app) {
            eprintln!("mi-settings watcher: failed to emit status: {e}");
        }
    }
    if tweaks_changed {
        if let Err(e) = state::emit_tweaks(app) {
            eprintln!("mi-settings watcher: failed to emit tweaks: {e}");
        }
    }
}

/// v1 Smart Lid enforcement. Returns true when a `status` emit is due.
fn smart_lid_pass(app: &AppHandle, external: Option<u32>) -> bool {
    let Some(external) = external else {
        return false;
    };
    let state = app.state::<AppState>();
    let mut changed = false;

    // Decide under the lock; write the power setting outside it.
    let need_write: Option<u32> = {
        let Ok(mut inner) = state.inner.lock() else {
            return false;
        };
        if inner.external_displays != external {
            inner.external_displays = external;
            changed = true;
        }
        if inner.smart_lid {
            let desired = if external > 0 { 0 } else { inner.fallback_action };
            (inner.last_applied != Some(desired)).then_some(desired)
        } else {
            None
        }
    };

    if let Some(desired) = need_write {
        match power::write_lid_action(desired) {
            Ok(()) => {
                if let Ok(mut inner) = state.inner.lock() {
                    // Only record if Smart Lid was not disabled meanwhile
                    // (the disable path restored the fallback already).
                    if inner.smart_lid {
                        inner.last_applied = Some(desired);
                        changed = true;
                    }
                }
            }
            Err(e) => eprintln!("mi-settings watcher: failed to set lid action: {e}"),
        }
    }
    changed
}

/// Armed-rule evaluation. Returns true when a `tweaks` emit is due.
fn rules_pass(app: &AppHandle, external: Option<u32>) -> bool {
    let state = app.state::<AppState>();

    // Snapshot the armed rules; never hold the lock across probes/applies.
    let armed: Vec<(String, Trigger, TweakAction, Option<bool>)> = {
        let Ok(inner) = state.inner.lock() else {
            return false;
        };
        inner
            .tweaks
            .iter()
            .filter(|t| t.kind == TweakKind::Rule && t.enabled)
            .filter_map(|t| match (&t.trigger, &t.action) {
                (Some(trigger), Some(action)) => Some((
                    t.id.clone(),
                    trigger.clone(),
                    action.clone(),
                    inner.rule_states.get(&t.id).copied(),
                )),
                _ => None,
            })
            .collect()
    };
    if armed.is_empty() {
        return false;
    }

    // Keep the tick cheap: only gather what the armed rules actually need.
    let needs_processes = armed
        .iter()
        .any(|(_, t, _, _)| matches!(t, Trigger::ProcessRunning { .. }));
    let needs_time = armed
        .iter()
        .any(|(_, t, _, _)| matches!(t, Trigger::TimeWindow { .. }));
    let needs_battery = armed
        .iter()
        .any(|(_, t, _, _)| matches!(t, Trigger::OnBattery));

    let ctx = triggers::EvalContext {
        external,
        processes: if needs_processes {
            triggers::running_process_names()
                .map_err(|e| eprintln!("mi-settings watcher: process snapshot failed: {e}"))
                .ok()
        } else {
            None
        },
        minutes: needs_time.then(triggers::local_minutes),
        on_battery: if needs_battery {
            triggers::on_battery()
                .map_err(|e| eprintln!("mi-settings watcher: battery probe failed: {e}"))
                .ok()
        } else {
            None
        },
    };

    // Fire the rules whose trigger truth changed (or was never evaluated).
    let mut fired: Vec<(String, bool, Result<String, String>)> = Vec::new();
    for (id, trigger, action, last) in &armed {
        let Some(truth) = triggers::evaluate_with(trigger, &ctx) else {
            continue; // probe unavailable this tick; keep previous state
        };
        if *last == Some(truth) {
            continue;
        }
        let result = tweaks::apply_action_side(action, truth);
        if let Err(e) = &result {
            eprintln!("mi-settings watcher: rule '{id}' apply failed: {e}");
        }
        fired.push((id.clone(), truth, result));
    }
    if fired.is_empty() {
        return false;
    }

    // Re-lock once to record outcomes (rule state + transient lastResult).
    let Ok(mut inner) = state.inner.lock() else {
        return false;
    };
    let inner = &mut *inner;
    for (id, truth, result) in fired {
        inner.rule_states.insert(id.clone(), truth);
        if let Some(tweak) = inner.tweaks.iter_mut().find(|t| t.id == id) {
            tweak.last_result = Some(match result {
                Ok(message) => LastResult { ok: true, message },
                Err(message) => LastResult { ok: false, message },
            });
        }
    }
    true
}
