# Mi-Settings — Design & API Contract

Minimalist Windows tweaks hub. Tauri 2 + Vue 3 + TS. Windows 11 only.
v1 features: **Smart Lid**, **manual lid action**, **Caffeine**, **launch at startup**, **system tray**.

## Product behavior

### Smart Lid (the flagship feature)
A background watcher (Rust thread, poll every 3 s) detects whether a **physical external display** is connected
(works in Duplicate mode — must count display *targets*, not logical monitors) and sets the lid-close action:

- external display present → lid action **0 = Do nothing** (AC + DC) → closing the lid keeps HDMI/TV playing
- no external display → lid action = **fallback action** (default **1 = Sleep**)

Only write power settings when the desired value differs from the last applied value.
**Safety:** when Smart Lid is toggled OFF, or the app exits while Smart Lid is ON → restore lid action to the fallback action.

### Manual lid action
When Smart Lid is OFF the user can set the lid action directly: 0 Do nothing / 1 Sleep / 2 Hibernate / 3 Shut down (applies to both AC and DC).
When Smart Lid is ON this control is disabled in the UI (the watcher owns the setting).

### Caffeine
Toggle that keeps system + display awake via `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)`.
MUST be called from a single dedicated thread (state is per-thread): use an mpsc channel; disable = `ES_CONTINUOUS` alone.
Not persisted — always starts OFF.

### Tray & lifecycle
- Tray icon (use `app.default_window_icon()`), tooltip "Mi-Settings".
- Menu: **Open Mi-Settings** / — / **Smart Lid** (check item) / **Caffeine** (check item) / — / **Quit**.
- Left-click tray → show + focus window. Menu toggles stay in sync with UI toggles.
- Window close button → `prevent_close()` + hide (app lives in tray). Quit only via tray menu.
- Single instance: relaunching shows + focuses existing window.
- Autostart plugin (`tauri-plugin-autostart`, arg `--hidden`). When launched with `--hidden`, do NOT show the window at startup; otherwise show it after setup (window starts `visible: false` to avoid flash).
- On setup: round window corners via `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE=33, DWMWCP_ROUND=2)` (undecorated windows are square by default).

### Persistence
JSON at `app_config_dir()/settings.json`: `{ "smart_lid": bool, "fallback_action": u32 }`. Load on start (Smart Lid resumes if it was ON), save on change. No plugin — plain `std::fs` + `serde_json`.

## Rust ↔ JS contract

`Status` (serde `rename_all = "camelCase"`), the single payload everywhere:

```json
{
  "externalDisplays": 0,     // count of active non-internal display targets
  "lidActionAc": 1,          // 0 nothing / 1 sleep / 2 hibernate / 3 shutdown
  "lidActionDc": 1,
  "smartLid": false,
  "caffeine": false,
  "autostart": false
}
```

Commands (all return fresh `Status`; all fallible ops return `Result<Status, String>`):

| command | JS invoke args |
|---|---|
| `get_status` | `{}` |
| `set_smart_lid` | `{ enabled: boolean }` |
| `set_lid_action` | `{ action: number }` (rejected/no-op while smartLid is on) |
| `set_caffeine` | `{ enabled: boolean }` |
| `set_autostart` | `{ enabled: boolean }` |

Event: backend emits **`status`** with a `Status` payload on every state change (watcher detection, tray toggle, command side-effects). Frontend: `get_status` once on mount + `listen('status', ...)` forever. UI state is ALWAYS the last received `Status` — no optimistic local state.

## Windows API notes (backend)

- **Lid action**: `PowerGetActiveScheme` → `PowerReadACValueIndex` / `PowerReadDCValueIndex` / `PowerWriteACValueIndex` / `PowerWriteDCValueIndex` → `PowerSetActiveScheme` to apply. Free scheme GUID with `LocalFree`.
  GUIDs (define manually as `windows_core::GUID::from_u128` or from values — do not hunt for crate constants):
  - subgroup `SUB_BUTTONS` = `4f971e89-eebd-4455-a8de-9e59040e7347`
  - setting `LIDACTION` = `5ca83367-6e45-459f-a27b-476b1d01c936`
- **External display detection**: `GetDisplayConfigBufferSizes` + `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)`; per path, `DisplayConfigGetDeviceInfo` with `DISPLAYCONFIG_TARGET_DEVICE_NAME` to read `outputTechnology`. Internal technologies: `INTERNAL`, `DISPLAYPORT_EMBEDDED`, `UDI_EMBEDDED` (and legacy LVDS). Everything else counts as external.
- windows crate `0.61`, features already in Cargo.toml. Tauri features `tray-icon` + `image-png` already set.

## Backend file layout (src-tauri/src/)

- `power.rs` — lid action read/write (native Power API)
- `display.rs` — external display counting
- `caffeine.rs` — dedicated-thread SetThreadExecutionState worker
- `watcher.rs` — Smart Lid polling thread (start/stop via AtomicBool or channel)
- `settings.rs` — load/save settings.json
- `state.rs` — `AppState` (Mutex-protected), `Status` struct, `make_status()` helper
- `tray.rs` — tray icon + menu construction, menu event handling
- `commands.rs` — the five `#[tauri::command]` fns
- `lib.rs` — Builder assembly: single-instance plugin FIRST, autostart plugin, state, tray, window setup (corner rounding, show unless `--hidden`), window close→hide handler, `RunEvent::Exit` → lid-action safety restore

## Frontend design language (src/)

Dark, translucent-over-Mica, minimalist. **No UI framework, no CSS library — hand-crafted.**

- Window bg: `rgba(13, 15, 20, 0.72)` over Mica; content never fully opaque black.
- Text: primary `#e8eaf0`, muted `#8a90a0`. Accent: `#7aa2ff` (single accent, used sparingly: active nav pill, toggle-on, status dot, focus rings).
- Font: `"Segoe UI Variable Display", "Segoe UI", system-ui`. Base 14px. Section labels: 11px, uppercase, letter-spacing 0.08em, muted.
- Radius: window 0 (DWM rounds it), cards 12px, controls 8px. Hairlines: `rgba(255,255,255,0.06)`.
- Transitions: 160ms ease. Subtle only — no bounces, no big movement.

Layout:
- **Titlebar** (40px, `data-tauri-drag-region`): left — 8px accent dot + "Mi-Settings" (13px, medium); right — minimize btn and close btn (close → `getCurrentWindow().hide()`), 46px wide hover targets, hover `rgba(255,255,255,0.06)`, close hover `#e81123`-tinted.
- **Sidebar** (190px): nav items with icon (inline SVG, 16px, stroke style) + label; active = soft pill `rgba(122,162,255,0.12)` + accent text. Items: **Power** (bolt icon), **General** (sliders icon). Bottom-pinned muted version tag "v0.1.0".
- **Content** (max-width 620px, 32px padding): page title (18px semibold) + setting cards.

Components: `Titlebar.vue`, `Sidebar.vue`, `SettingCard.vue` (card = one setting: title 14px medium, caption 12.5px muted below, control right-aligned, vertically centered), `ToggleSwitch.vue` (44×24, custom, animated knob, accent when on), `SelectMenu.vue` (custom minimal select, native `<select>` styled is acceptable), `StatusPill.vue`.

**Power page**:
1. StatusPill row: dot (accent + soft glow when `externalDisplays > 0`, muted gray otherwise) + text: "External display connected — lid closes safely" / "No external display — lid will sleep the PC" (adapt wording to actual status incl. smartLid off).
2. Card "Smart Lid" — toggle. Caption: "Keep the TV playing when you close the lid. Automatically switches back to Sleep when no screen is connected."
3. Card "When I close the lid" — SelectMenu (Do nothing / Sleep / Hibernate / Shut down). Disabled + hint "Managed by Smart Lid" when smartLid on.
4. Card "Caffeine" — toggle. Caption: "Keep the PC and screen awake, even without activity."

**General page**:
1. Card "Launch at startup" — toggle. Caption: "Start Mi-Settings quietly in the tray when you log in."
2. Card "About" — app name, version, "A minimalist Windows tweaks hub."

State: `src/composables/useStatus.ts` — holds `ref<Status | null>`, does initial `invoke('get_status')`, subscribes `listen('status')`, exposes typed action fns wrapping each command. Views never call `invoke` directly.

Files: replace `App.vue` entirely (shell: titlebar + sidebar + view switch via `ref`, no router). `src/styles.css` global. Delete greet demo remnants. `src/types.ts` for `Status`.
