//! Tray icon, tray menu, and menu event handling.

use tauri::menu::{CheckMenuItem, MenuBuilder, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::commands;
use crate::state::{self, AppState, InnerState};

const MENU_OPEN: &str = "open";
const MENU_SMART_LID: &str = "smart_lid";
const MENU_CAFFEINE: &str = "caffeine";
const MENU_QUIT: &str = "quit";

/// Build the tray icon + menu and store the check-item handles in state so
/// `state::emit_status` can keep them in sync with every state change.
pub fn setup(app: &AppHandle, smart_lid: bool) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Open Mi-Settings", true, None::<&str>)?;
    let smart = CheckMenuItem::with_id(app, MENU_SMART_LID, "Smart Lid", true, smart_lid, None::<&str>)?;
    let caffeine = CheckMenuItem::with_id(app, MENU_CAFFEINE, "Caffeine", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;

    let menu = MenuBuilder::new(app)
        .item(&open)
        .separator()
        .item(&smart)
        .item(&caffeine)
        .separator()
        .item(&quit)
        .build()?;

    {
        let state = app.state::<AppState>();
        let mut inner = state
            .inner
            .lock()
            .expect("state mutex poisoned during setup");
        inner.tray_smart_lid = Some(smart.clone());
        inner.tray_caffeine = Some(caffeine.clone());
    }

    TrayIconBuilder::with_id("mi-settings-tray")
        .icon(
            app.default_window_icon()
                .expect("missing default window icon")
                .clone(),
        )
        .tooltip("Mi-Settings")
        .menu(&menu)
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

    Ok(())
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().0.as_str() {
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
