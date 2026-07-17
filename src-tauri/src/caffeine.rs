//! Keep-awake worker. `SetThreadExecutionState` with `ES_CONTINUOUS` is
//! per-thread state, so all calls must come from one dedicated, long-lived
//! thread. Commands talk to it through an mpsc channel.

use std::sync::mpsc::{self, Sender};
use std::thread;

use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

/// Spawn the dedicated caffeine thread and return its control channel.
/// `true` = keep system + display awake, `false` = release.
pub fn spawn() -> Sender<bool> {
    let (tx, rx) = mpsc::channel::<bool>();
    thread::spawn(move || {
        while let Ok(enabled) = rx.recv() {
            let flags = if enabled {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            let previous = unsafe { SetThreadExecutionState(flags) };
            if previous.0 == 0 {
                eprintln!("mi-settings caffeine: SetThreadExecutionState failed");
            }
        }
        // Channel closed (app shutting down): release any held request.
        let _ = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    });
    tx
}
