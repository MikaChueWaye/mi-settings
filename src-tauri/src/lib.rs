//! Mi-Settings backend assembly: plugins, managed state, tray, window
//! chrome, watcher thread, and the lid-action safety restore on exit.

mod appearance;
mod caffeine;
mod commands;
mod curtain;
mod display;
mod hotkeys;
mod power;
mod projection;
mod registry;
mod script;
mod settings;
mod state;
mod tray;
mod trayicon;
mod triggers;
mod tweaks;
mod watcher;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Single-instance MUST be the first registered plugin.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            let loaded = settings::load(&handle);
            // Settings owns a map now (not Copy); grab the scalars used
            // below before the struct moves into AppState::new.
            let smart_lid_on = loaded.smart_lid;
            let fallback_action = loaded.fallback_action;
            let tweak_list = tweaks::load(&handle);
            let appearance_cfg = appearance::load(&handle);
            let external = display::count_external().unwrap_or_else(|e| {
                eprintln!("mi-settings: initial display detection failed: {e}");
                0
            });
            let caffeine_tx = caffeine::spawn();
            app.manage(state::AppState::new(
                loaded,
                external,
                caffeine_tx,
                tweak_list,
                appearance_cfg.clone(),
            ));

            // Smart Lid was ON last session: enforce the desired action now.
            if smart_lid_on {
                let desired = if external > 0 { 0 } else { fallback_action };
                match power::write_lid_action(desired) {
                    Ok(()) => {
                        let app_state = handle.state::<state::AppState>();
                        if let Ok(mut inner) = app_state.inner.lock() {
                            inner.last_applied = Some(desired);
                        };
                    }
                    Err(e) => eprintln!("mi-settings: initial Smart Lid apply failed: {e}"),
                }
            }

            tray::setup(&handle)?;

            // Apply the persisted appearance (backdrop effects + tray icon)
            // now that both the window and the tray exist.
            appearance::apply(&handle, &appearance_cfg);

            if let Some(window) = app.get_webview_window("main") {
                let hidden = std::env::args().any(|arg| arg == "--hidden");
                if !hidden {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            // Arm rules: rule_states starts empty, so the watcher's first
            // tick (it runs immediately, on its own worker thread) evaluates
            // every enabled rule and applies its current side — the same
            // startup enforcement Smart Lid gets above.
            watcher::spawn(handle.clone());

            // Register every configured global hotkey (built-ins + customs).
            hotkeys::resync(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // The app lives in the tray; closing just hides the window.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::set_smart_lid,
            commands::set_lid_action,
            commands::set_caffeine,
            commands::set_autostart,
            commands::list_tweaks,
            commands::upsert_tweak,
            commands::delete_tweak,
            commands::set_tweak_enabled,
            commands::test_tweak,
            commands::list_builtins,
            commands::set_builtin_enabled,
            commands::configure_builtin,
            commands::get_appearance,
            commands::set_appearance
        ])
        .build(tauri::generate_context!())
        .expect("error while building Mi-Settings")
        .run(|app, event| match event {
            // Tauri's hwnd() getter is unreliable around startup on Windows,
            // so we round corners by enumerating this process's own top-level
            // windows via Win32 directly (retrying briefly from a thread
            // until the window exists).
            tauri::RunEvent::Ready => {
                std::thread::spawn(|| {
                    for _ in 0..50 {
                        if round_corners_all() {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    eprintln!("mi-settings: corner rounding gave up after retries");
                });
            }
            tauri::RunEvent::Exit => restore_lid_on_exit(app),
            _ => {}
        });
}

/// Safety net: if the app exits while Smart Lid is ON, put the lid action
/// back to the fallback so a closed lid never leaves the PC running headless.
fn restore_lid_on_exit(app: &tauri::AppHandle) {
    let Some(app_state) = app.try_state::<state::AppState>() else {
        return;
    };
    let fallback = {
        let Ok(inner) = app_state.inner.lock() else {
            return;
        };
        if !inner.smart_lid {
            return;
        }
        inner.fallback_action
    };
    if let Err(e) = power::write_lid_action(fallback) {
        eprintln!("mi-settings: failed to restore lid action on exit: {e}");
    }
}

/// Undecorated windows get square corners by default; ask DWM to round every
/// top-level window belonging to this process (i.e. the main window).
/// Returns true once at least one window was rounded.
fn round_corners_all() -> bool {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            let preference = DWMWCP_ROUND;
            let applied = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &preference as *const _ as *const core::ffi::c_void,
                std::mem::size_of_val(&preference) as u32,
            )
            .is_ok();
            if applied {
                *(lparam.0 as *mut bool) = true;
            }
        }
        BOOL(1) // keep enumerating
    }

    let mut applied = false;
    let _ = unsafe {
        EnumWindows(
            Some(callback),
            LPARAM(&mut applied as *mut bool as isize),
        )
    };
    applied
}
