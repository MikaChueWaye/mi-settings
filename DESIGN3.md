# Mi-Settings v0.3 — Unified Tweaks + Screen curtain + Projection + Hotkeys (addendum)

Extends DESIGN.md + DESIGN2.md. Version 0.3.0 everywhere. The Power page is REMOVED; everything lives in a renamed **Tweaks** page. Every tweak (built-in and custom) can be pinned to tray and bound to a global hotkey.

## A. Built-in tweaks

Built-ins are native-backed tweaks rendered in the same list as custom ones. Model (serde camelCase):

```jsonc
// BuiltinTweak — derived from state, event/command payload only
{
  "id": "smart_lid" | "caffeine" | "screen_curtain" | "projection",
  "enabled": false,
  "pinToTray": true,            // persisted in settings.json (see D)
  "hotkey": "Ctrl+Alt+D" | null, // persisted in settings.json
  "lastResult": { "ok": true, "message": "" } | null   // transient
}
```

Name/description/icon for built-ins are FRONTEND constants (not persisted, not in the payload):
- `smart_lid` — "Smart Lid", bolt icon. Existing behavior, unchanged semantics.
- `caffeine` — "Caffeine", sun icon. Unchanged semantics.
- `screen_curtain` — "Screen curtain", moon icon. "Turns the laptop screen black without touching the display setup — the TV keeps playing, nothing resizes. Leave the lid open."
- `projection` — "Watch on TV", display icon. "Second-screen-only: the TV takes over at its native resolution. With this on, closing the lid causes no adjustment at all. Turn off to return to Duplicate."

### screen_curtain (new, `curtain.rs`)
- ON: read current internal-panel brightness, remember it in state (`prev_brightness: Option<u32>`), then set brightness 0.
- OFF: restore remembered value (fallback 70 if unknown).
- Implementation via the existing hidden-window PowerShell runner (script.rs), embedded one-liners:
  - read: `(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness`
  - write: `(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1) | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{Timeout=0; Brightness=<n>}`
- WMI brightness only exists on internal panels → external displays untouched by construction. If the query fails (no internal panel / desktop PC), toggle fails with clear lastResult message.
- 5 s timeout for these internal scripts (not 30).

### projection (new, `projection.rs`)
- ON: `SetDisplayConfig(None, None, SDC_TOPOLOGY_EXTERNAL | SDC_APPLY)`; OFF: `SDC_TOPOLOGY_CLONE | SDC_APPLY`.
- windows crate, Win32_Devices_Display (feature present). Non-SUCCESS → Err with the code; ON with no external display fails cleanly.
- State is declarative: `enabled` reflects the last commanded topology, initialized `false` at startup (do NOT try to infer current topology).
- Interplay: independent of Smart Lid. No special casing — the watcher's externalDisplay count naturally reflects topology.

### Commands
| command | args | returns |
|---|---|---|
| `list_builtins` | `{}` | `Vec<BuiltinTweak>` |
| `set_builtin_enabled` | `{ id: string, enabled: boolean }` | `Vec<BuiltinTweak>` — smart_lid routes to the existing apply_smart_lid core; caffeine to caffeine core; curtain/projection as above. Failure → enabled unchanged + lastResult set |
| `configure_builtin` | `{ id: string, pinToTray: boolean, hotkey: string \| null }` | `Vec<BuiltinTweak>` — persists, resyncs tray + hotkeys; invalid/conflicting hotkey → Err(String), nothing changed |

Event **`builtins`**: full `Vec<BuiltinTweak>` after every change (incl. tray/hotkey-originated). `set_smart_lid`/`set_caffeine` v1 commands REMAIN for compatibility and now also emit `builtins`; `Status`/`status` event keep all v1 fields (frontend still uses them for the status pill + lid-action select).

## B. Global hotkeys

- `CustomTweak` gains `"hotkey": string | null` (persisted in tweaks.json).
- Backend-only registration via `tauri-plugin-global-shortcut` (Rust API; no JS plugin, no new capability). `hotkeys.rs`: `resync(app)` — unregister_all, then register every non-null hotkey among builtins + customs; handler toggles the tweak through the same core paths as tray (spawned, never blocking the handler thread). Called at startup and after any mutation that touches hotkeys.
- Registration failure for one hotkey (conflict with another app): eprintln + that tweak's lastResult set; others still registered. `configure_builtin`/`upsert_tweak` with a hotkey that PARSES but collides inside the app's own set → Err listing the collision.
- Accepted format: modifiers `Ctrl`/`Alt`/`Shift`/`Super` + `+` + single key (letter, digit, F1–F12), e.g. `Ctrl+Alt+D`. Backend parses to the plugin's Shortcut type; parse failure → Err.

## C. Frontend restructure

- Sidebar: **Tweaks** (wand, first), Appearance, General. Power page and its nav item deleted. Default page = Tweaks.
- `TweaksPage.vue`:
  1. StatusPill (unchanged wording/logic — keeps using `status`).
  2. Section label "Built-in": four builtin cards — glyph, name, description, lastResult dot, pin pill, hotkey chip (e.g. `Ctrl+Alt+D`, muted mono), ToggleSwitch, edit (pencil) → **BuiltinEditor** modal (slim: pin-to-tray checkbox, hotkey capture field only). NO delete.
  3. Card "When I close the lid" directly under Smart Lid's card: config-only card (no toggle) hosting the existing lid-action SelectMenu + "Managed by Smart Lid" disabled state — exactly the old Power page control.
  4. Section label "Custom": existing custom cards + hotkey chip when set; "New tweak" button stays in the page header.
- `TweakEditor.vue`: new "Hotkey" capture field (footer row, next to pin-to-tray): read-only input that on focus captures the next chord via keydown (preventDefault; Escape cancels; Backspace clears; must include ≥1 modifier), displays `Ctrl+Alt+D` format; sent as `hotkey`. Show backend Err (hotkey conflict) inline without closing the modal.
- `BuiltinEditor.vue`: reuses the same hotkey capture + pin checkbox; calls `configure_builtin`.
- `useBuiltins.ts` composable: same singleton pattern (list_builtins + `builtins` event); actions setEnabled/configure. PowerPage.vue and its references deleted; Caffeine/SmartLid cards no longer use `useStatus` for toggling (they go through useBuiltins) but the pill and lid select still use `useStatus`.
- Titles: sidebar item and page title say "Tweaks".

## D. Persistence (settings.json extension — settings.rs)

```jsonc
{ "smart_lid": bool, "fallback_action": u32,
  "builtin_config": { "<id>": { "pinToTray": bool, "hotkey": "Ctrl+Alt+D" | null } } }
```
Missing `builtin_config` (v0.2 upgrade) → defaults: smart_lid + caffeine pinned (matches v0.2 tray), curtain + projection pinned too (they're the point of the tray), all hotkeys null.

## E. Tray

Menu: Open / — / built-ins with `pinToTray` ✓ (order: smart_lid, caffeine, screen_curtain, projection) / — / pinned customs ✓ / — / Quit. All through the existing rebuild mechanism; check-item map covers builtins + customs uniformly.

## F. Plumbing (orchestrator-owned, already done)

- Cargo.toml: + `tauri-plugin-global-shortcut = "2"`; version 0.3.0. package.json/tauri.conf.json → 0.3.0. No capability changes, no npm additions.
- lib.rs: register global-shortcut plugin, hotkeys::resync at startup (after state manage), builtins listed at startup.

## G. Non-negotiables

- v1/v2 semantics: Smart Lid, lid-action select behavior, exit restore, caffeine, custom tweaks, rules, appearance — all byte-for-byte behavior-compatible. `set_lid_action` contract unchanged.
- Curtain never touches topology; projection never touches brightness.
- No Mutex held across script/SetDisplayConfig/power I/O (existing discipline).
- `cargo check` and `npm run build` clean before the round ends.
