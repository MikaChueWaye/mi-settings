//! Smart Lid watcher: polls the display topology every 3 seconds, keeps the
//! cached external-display count fresh, and (while Smart Lid is enabled)
//! enforces the desired lid-close action. Only writes power settings when
//! the desired value differs from the last applied one.

use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::state::{self, AppState};
use crate::{display, power};

const POLL_INTERVAL: Duration = Duration::from_secs(3);

pub fn spawn(app: AppHandle) {
    thread::spawn(move || loop {
        tick(&app);
        thread::sleep(POLL_INTERVAL);
    });
}

fn tick(app: &AppHandle) {
    let external = match display::count_external() {
        Ok(count) => count,
        Err(e) => {
            eprintln!("mi-settings watcher: display detection failed: {e}");
            return;
        }
    };

    let state = app.state::<AppState>();
    let mut changed = false;
    {
        let Ok(mut inner) = state.inner.lock() else {
            return;
        };
        if inner.external_displays != external {
            inner.external_displays = external;
            changed = true;
        }
        if inner.smart_lid {
            let desired = if external > 0 { 0 } else { inner.fallback_action };
            if inner.last_applied != Some(desired) {
                match power::write_lid_action(desired) {
                    Ok(()) => {
                        inner.last_applied = Some(desired);
                        changed = true;
                    }
                    Err(e) => {
                        eprintln!("mi-settings watcher: failed to set lid action: {e}");
                    }
                }
            }
        }
    }

    if changed {
        if let Err(e) = state::emit_status(app) {
            eprintln!("mi-settings watcher: failed to emit status: {e}");
        }
    }
}
