//! Tray icon, dynamic tray menu (Open / Smart Lid / Caffeine / pinned
//! tweaks / Quit), and menu event handling.

use std::collections::HashMap;

use tauri::menu::{CheckMenuItem, MenuBuilder, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::commands;
use crate::state::{self, AppState, InnerState};

pub const TRAY_ID: &str = "mi-settings-tray";
const MENU_OPEN: &str = "open";
const MENU_SMART_LID: &str = "smart_lid";
const MENU_CAFFEINE: &str = "caffeine";
const MENU_QUIT: &str = "quit";
/// Menu ids for pinned tweaks are "tweak:<tweak id>".
const TWEAK_MENU_PREFIX: &str = "tweak:";

/// Build the tray icon, then install the initial menu via `rebuild_menu`
/// (which also stores the check-item handles in state for live sync).
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(
            app.default_window_icon()
                .expect("missing default window icon")
                .clone(),
        )
        .tooltip("Mi-Settings")
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    if let Err(e) = rebuild_menu(app) {
        eprintln!("mi-settings: initial tray menu build failed: {e}");
    }
    Ok(())
}

/// Construct a fresh menu — Open / — / Smart Lid ✓ / Caffeine ✓ / — /
/// pinned tweaks ✓ / — / Quit — install it with `set_menu`, and refresh
/// the id -> CheckMenuItem handle map in state atomically. Call whenever
/// the pinned set may have changed (upsert/delete) and at startup.
pub fn rebuild_menu(app: &AppHandle) -> Result<(), String> {
    let (smart_lid, caffeine, pinned) = {
        let app_state = app.state::<AppState>();
        let inner = app_state
            .inner
            .lock()
            .map_err(|_| state::LOCK_ERR.to_string())?;
        let pinned: Vec<(String, String, bool)> = inner
            .tweaks
            .iter()
            .filter(|t| t.pin_to_tray)
            .map(|t| (t.id.clone(), t.name.clone(), t.enabled))
            .collect();
        (inner.smart_lid, inner.caffeine, pinned)
    };

    let err = |e: tauri::Error| format!("tray menu construction failed: {e}");
    let open = MenuItem::with_id(app, MENU_OPEN, "Open Mi-Settings", true, None::<&str>)
        .map_err(err)?;
    let smart = CheckMenuItem::with_id(app, MENU_SMART_LID, "Smart Lid", true, smart_lid, None::<&str>)
        .map_err(err)?;
    let caffeine_item =
        CheckMenuItem::with_id(app, MENU_CAFFEINE, "Caffeine", true, caffeine, None::<&str>)
            .map_err(err)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>).map_err(err)?;

    let mut tweak_items: HashMap<String, CheckMenuItem<Wry>> = HashMap::new();
    let mut builder = MenuBuilder::new(app)
        .item(&open)
        .separator()
        .item(&smart)
        .item(&caffeine_item)
        .separator();
    if !pinned.is_empty() {
        for (id, name, enabled) in &pinned {
            let item = CheckMenuItem::with_id(
                app,
                format!("{TWEAK_MENU_PREFIX}{id}"),
                name,
                true,
                *enabled,
                None::<&str>,
            )
            .map_err(err)?;
            builder = builder.item(&item);
            tweak_items.insert(id.clone(), item);
        }
        builder = builder.separator();
    }
    let menu = builder.item(&quit).build().map_err(err)?;

    let tray = app
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| "tray icon not found".to_string())?;
    tray.set_menu(Some(menu))
        .map_err(|e| format!("tray set_menu failed: {e}"))?;

    let app_state = app.state::<AppState>();
    let mut inner = app_state
        .inner
        .lock()
        .map_err(|_| state::LOCK_ERR.to_string())?;
    inner.tray_smart_lid = Some(smart);
    inner.tray_caffeine = Some(caffeine_item);
    inner.tray_tweak_items = tweak_items;
    Ok(())
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let menu_id = event.id().0.as_str();

    if let Some(tweak_id) = menu_id.strip_prefix(TWEAK_MENU_PREFIX) {
        let current = {
            let app_state = app.state::<AppState>();
            app_state
                .inner
                .lock()
                .ok()
                .and_then(|inner| {
                    inner
                        .tweaks
                        .iter()
                        .find(|t| t.id == tweak_id)
                        .map(|t| t.enabled)
                })
                .unwrap_or(false)
        };
        // Tweaks can run 30 s scripts: NEVER apply synchronously inside the
        // tray event handler — spawn, and route through the same core fn as
        // the `set_tweak_enabled` command.
        let app = app.clone();
        let tweak_id = tweak_id.to_string();
        std::thread::spawn(move || {
            if let Err(e) = commands::apply_tweak_enabled(&app, &tweak_id, !current) {
                eprintln!("mi-settings tray: tweak toggle failed: {e}");
                // Re-sync the auto-toggled check item with the real state.
                let _ = state::emit_tweaks(&app);
            }
        });
        return;
    }

    match menu_id {
        MENU_OPEN => show_main_window(app),
        MENU_SMART_LID => {
            let current = current_flag(app, |inner| inner.smart_lid);
            if let Err(e) = commands::apply_smart_lid(app, !current) {
                eprintln!("mi-settings tray: Smart Lid toggle failed: {e}");
                // Re-sync the auto-toggled check item with the real state.
                let _ = state::emit_status(app);
            }
        }
        MENU_CAFFEINE => {
            let current = current_flag(app, |inner| inner.caffeine);
            if let Err(e) = commands::apply_caffeine(app, !current) {
                eprintln!("mi-settings tray: Caffeine toggle failed: {e}");
                let _ = state::emit_status(app);
            }
        }
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

fn current_flag(app: &AppHandle, read: impl Fn(&InnerState) -> bool) -> bool {
    let state = app.state::<AppState>();
    let value = state.inner.lock().map(|inner| read(&inner)).unwrap_or(false);
    value
}

/// Show + focus the main window (tray click, "Open" menu item, and the
/// single-instance callback all land here).
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
}
