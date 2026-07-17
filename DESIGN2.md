# Mi-Settings v0.2 — Tweak Studio + Appearance (contract addendum)

Extends DESIGN.md (v1 stays valid). Two new sidebar pages: **My Tweaks** and **Appearance**. Version bumps to 0.2.0 everywhere.

## A. Custom tweaks ("Tweak Studio")

### Data model — `CustomTweak` (serde camelCase, stored as array in `app_config_dir()/tweaks.json`)

```jsonc
{
  "id": "tw_<12 hex chars>",        // backend-assigned when empty on upsert
  "name": "Hide desktop icons",
  "description": "",                 // optional caption
  "icon": "sparkles",                // key from the built-in glyph set (below)
  "kind": "script" | "registry" | "rule",
  "pinToTray": false,
  "enabled": false,                  // toggle state (script/registry) or armed (rule); persisted

  // kind == "script"
  "onScript": "...",                 // PowerShell, runs when toggled ON
  "offScript": "...",                // runs when toggled OFF

  // kind == "registry"
  "regRoot": "HKCU" | "HKLM",
  "regPath": "Software\\...",        // without root prefix
  "regValueName": "NoDesktop",
  "regType": "dword" | "string",
  "onData": "1", "offData": "0",     // written as chosen type (dword parses u32)

  // kind == "rule"  (the Smart Lid pattern, generalized)
  "trigger": { "type": "externalDisplay" }
           | { "type": "onBattery" }
           | { "type": "processRunning", "process": "vlc.exe" }   // case-insensitive exe name
           | { "type": "timeWindow", "start": "21:00", "end": "07:00" },  // wraps midnight if start > end
  "action": { /* same fields as a script OR registry tweak: {kind:"script",onScript,offScript} or {kind:"registry",...} */ },

  // transient, NEVER persisted to disk (strip on save; present in command/event payloads)
  "lastResult": { "ok": true, "message": "" } | null
}
```

Semantics:
- **script/registry toggle**: `set_tweak_enabled(id, true)` applies the ON side immediately (runs script / writes registry), `false` applies OFF. State persisted. NOT re-applied at app startup (display state only).
- **rule**: `enabled=true` arms it. The watcher (existing 3 s loop, generalized into a rule engine) evaluates the trigger each tick; on **change** of trigger truth it applies the action's ON/OFF side. On arming (and at startup for armed rules), evaluate once and apply the current side immediately (same as Smart Lid's initial enforcement). Disarming applies nothing.
- Script execution: `powershell -NoProfile -ExecutionPolicy Bypass -Command <script>` with `CREATE_NO_WINDOW` (0x08000000 via `std::os::windows::process::CommandExt::creation_flags`) — no console flashes. 30 s timeout (kill process, report timeout). Capture exit code + stderr → `lastResult`.
- Registry: use the `winreg` crate. HKLM writes will fail without elevation → clear error in `lastResult`, toggle state rolls back.
- Trigger evaluators live in `triggers.rs`: externalDisplay reuses `display::count_external()`; onBattery via `GetSystemPowerStatus` (ACLineStatus == 0); processRunning via Toolhelp32 snapshot (`CreateToolhelp32Snapshot` + `Process32FirstW/NextW`, compare exe name case-insensitively); timeWindow via `GetLocalTime`.
- Corrupted tweaks.json → rename to `tweaks.json.bak`, start with empty list, eprintln.

### Commands (all return the full fresh `Vec<CustomTweak>` unless noted; `Result<_, String>`)

| command | args | notes |
|---|---|---|
| `list_tweaks` | `{}` | |
| `upsert_tweak` | `{ tweak: CustomTweak }` | assigns id if empty; validates (name non-empty, kind fields coherent) |
| `delete_tweak` | `{ id: string }` | disarms/rule cleanup; frontend confirms first (in-app modal) |
| `set_tweak_enabled` | `{ id: string, enabled: boolean }` | applies side / arms rule; on apply failure returns Ok list with `lastResult.ok=false` and `enabled` unchanged |
| `test_tweak` | `{ tweak: CustomTweak, side: "on" \| "off" }` → `String` | runs without saving (editor Test buttons); rule tweaks test their action |

Event **`tweaks`**: full `Vec<CustomTweak>` (with lastResult) emitted after every mutation, rule fire, or tray toggle. Frontend mirrors it exactly (same non-optimistic pattern as `status`).

### Tray integration
Menu becomes: Open / — / Smart Lid ✓ / Caffeine ✓ / — / *(pinned tweaks as CheckMenuItems, in list order)* / — / Quit.
Rebuild the whole tray menu (`tray.set_menu`) whenever the pinned set changes; keep id→CheckMenuItem handles in state for `set_checked` sync on every change. Tray click on a pinned tweak routes through the same core fn as `set_tweak_enabled`.

## B. Appearance

### Data model — `Appearance` (serde camelCase, `app_config_dir()/appearance.json`)

```jsonc
{
  "accent": "#7aa2ff",
  "bgTint": "#0d0f14",
  "bgOpacity": 0.72,            // 0.3–1.0
  "backdrop": "mica" | "acrylic" | "solid",
  "mode": "dark" | "light",
  "cornerRadius": 12,           // px, 0–20, cards
  "fontScale": 1.0,             // 0.85–1.25
  "trayIcon": { "type": "default" }
            | { "type": "dot", "color": "#7aa2ff" }
            | { "type": "custom", "path": "C:\\...\\my.png" }
}
```

### Commands
| command | args |
|---|---|
| `get_appearance` | `{}` → `Appearance` |
| `set_appearance` | `{ appearance: Appearance }` → `Appearance` — persists; applies backdrop live via `window.set_effects` (mica/acrylic; solid = clear effects); applies tray icon live |

Tray icon rendering (backend, `trayicon.rs`): `default` = `app.default_window_icon()`; `dot` = procedurally generated 32×32 RGBA circle (anti-aliased edge, given color, transparent bg) via `tauri::image::Image::new_owned`; `custom` = `tauri::image::Image::from_path` (PNG; on failure keep current + eprintln, don't crash).

### Frontend theming
- All colors/radii/font-size flow through CSS variables on `:root`; a `useAppearance.ts` composable loads once, exposes `apply(appearance)` that sets vars + `data-theme="light|dark"` attribute, and wraps `set_appearance`.
- Light palette: bg tint default `#f2f3f7`, text primary `#1a1c22`, muted `#5c6270`, hairlines `rgba(0,0,0,0.08)`; accent unchanged. Shell bg = bgTint at bgOpacity (over Mica/Acrylic); backdrop "solid" forces opacity 1.0 rendering (keep stored value).
- AppearancePage controls: accent (8 preset swatches + free hex input), background tint (same pattern), opacity slider, backdrop SelectMenu, mode segmented control, corner radius slider, font scale slider, tray icon picker (default / dot+color / custom PNG via `@tauri-apps/plugin-dialog` open dialog), and a "Reset to defaults" ghost button (confirm modal).
- Every change applies live (call `set_appearance` debounced 250 ms for sliders, immediate for discrete picks).

## C. UI — new pages & components

Sidebar order: Power, **My Tweaks** (wand icon), **Appearance** (palette icon), General. Version tag reads `getVersion()` from `@tauri-apps/api/app` (drop the hardcoded string).

**TweaksPage**: header row (page title + primary "New tweak" button, accent bg, 8px radius). Empty state: centered muted illustration-less copy ("No custom tweaks yet — create your first one."). Each tweak = SettingCard: glyph icon left, name+description, right side: last-result dot (green ok / red failed, tooltip = message; hidden when null) + pin indicator (tiny pin glyph when pinToTray) + ToggleSwitch + overflow: edit (pencil) and delete (trash) icon buttons, 28px hover targets.

**TweakEditor** — modal overlay (`rgba(0,0,0,0.45)` backdrop + blur(4px), card 560px max, same radius/hairline language, 200ms fade+scale-in): name, description, icon picker (grid of the glyph set), kind segmented control (Script / Registry / Rule; locked when editing an existing tweak), kind-specific fields:
- Script: two textareas (mono 12.5px, `Cascadia Mono, Consolas`, min 4 rows) labeled "When turned ON" / "When turned OFF", each with a "Test" ghost button calling `test_tweak` (result inline under the field, green/red).
- Registry: root select (HKCU/HKLM + hint "HKLM usually needs admin"), path, value name, type select, ON data, OFF data, Test ON/OFF buttons.
- Rule: trigger select (External display connected / On battery / Process running / Time window) + param fields per type (process name input; start/end time inputs), then a nested "Action" section = the Script or Registry field-set (sub-select which).
- Footer: pin-to-tray checkbox left, Cancel ghost + Save primary right. Validation inline (disable Save until valid).

**ConfirmModal** (shared): used for tweak delete and appearance reset.

Built-in glyph set (icon picker + cards), inline stroke SVGs keyed: `sparkles, bolt, moon, sun, display, shield, folder, terminal, clock, cpu, wifi, volume`.

## D. Plumbing checklist (foundations — already done by the orchestrator, listed for reference)

- Cargo.toml: + `winreg = "0.55"`, `tauri-plugin-dialog = "2"`, windows features + `Win32_System_Diagnostics_ToolHelp`; version 0.2.0
- package.json: + `@tauri-apps/plugin-dialog`; version 0.2.0
- tauri.conf.json: version 0.2.0
- capabilities: + `dialog:default`
- lib.rs registers dialog plugin + new commands; state carries tweaks + rule last-states + appearance

## E. Backend file layout (new/changed)

- `tweaks.rs` — CustomTweak model, load/save (strip lastResult), validation, apply_side (script/registry dispatch), id generation
- `script.rs` — PowerShell runner (no-window, timeout, result capture)
- `registry.rs` — winreg read/write helpers
- `triggers.rs` — the four trigger evaluators
- `trayicon.rs` — tray icon rendering (default/dot/custom)
- `appearance.rs` — Appearance model, load/save, apply (set_effects + tray icon)
- `watcher.rs` — generalized: smart-lid enforcement (unchanged semantics) + armed-rule evaluation each tick
- `state.rs` — extended InnerState (tweaks, rule_states map id→bool, appearance, tray menu item handles map)
- `tray.rs` — dynamic menu rebuild incl. pinned tweaks
- `commands.rs` — five new tweak commands + two appearance commands
- `lib.rs` — plugin + handler registration, startup: load tweaks/appearance, apply appearance, arm rules

## F. Non-negotiables

- Never persist `lastResult`. Never re-run script toggles at startup. Rules DO apply once when armed.
- Watcher tick must stay cheap: only snapshot processes when at least one armed rule needs processRunning; only call GetLocalTime when a timeWindow rule is armed.
- All new mutations emit `tweaks` (and `status` only where v1 already did).
- Frontend stays non-optimistic everywhere.
- `npm run build` (vue-tsc strict) and `cargo check` must both pass before the round ends.
