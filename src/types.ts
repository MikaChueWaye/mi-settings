/** Mirror of the Rust `Status` struct (serde camelCase) — see DESIGN.md. */
export interface Status {
  /** Count of active non-internal display targets. */
  externalDisplays: number;
  /** 0 nothing / 1 sleep / 2 hibernate / 3 shutdown. */
  lidActionAc: number;
  lidActionDc: number;
  smartLid: boolean;
  caffeine: boolean;
  autostart: boolean;
}

export type Page = "tweaks" | "appearance" | "general";

export interface SelectOption<T extends string | number = number> {
  value: T;
  label: string;
}

/* ------------------------------------------------------------------ */
/* v0.2 — Custom tweaks (see DESIGN2.md §A)                            */
/* ------------------------------------------------------------------ */

/** Built-in glyph set used by the icon picker and tweak cards. */
export const GLYPH_KEYS = [
  "sparkles",
  "bolt",
  "moon",
  "sun",
  "display",
  "shield",
  "folder",
  "terminal",
  "clock",
  "cpu",
  "wifi",
  "volume",
] as const;

export type GlyphKey = (typeof GLYPH_KEYS)[number];

export type TweakKind = "script" | "registry" | "rule";
export type TweakSide = "on" | "off";
export type RegRoot = "HKCU" | "HKLM";
export type RegType = "dword" | "string";

export type TriggerType =
  | "externalDisplay"
  | "onBattery"
  | "processRunning"
  | "timeWindow";

export type TweakTrigger =
  | { type: "externalDisplay" }
  | { type: "onBattery" }
  | { type: "processRunning"; process: string }
  | { type: "timeWindow"; start: string; end: string };

export type TweakAction =
  | { kind: "script"; onScript: string; offScript: string }
  | {
      kind: "registry";
      regRoot: RegRoot;
      regPath: string;
      regValueName: string;
      regType: RegType;
      onData: string;
      offData: string;
    };

export interface TweakResult {
  ok: boolean;
  message: string;
}

/** Mirror of the Rust `CustomTweak` struct (serde camelCase) — see DESIGN2.md. */
export interface CustomTweak {
  id: string;
  name: string;
  description: string;
  icon: GlyphKey;
  kind: TweakKind;
  pinToTray: boolean;
  enabled: boolean;

  // kind == "script"
  onScript?: string;
  offScript?: string;

  // kind == "registry"
  regRoot?: RegRoot;
  regPath?: string;
  regValueName?: string;
  regType?: RegType;
  onData?: string;
  offData?: string;

  // kind == "rule"
  trigger?: TweakTrigger;
  action?: TweakAction;

  /** Global hotkey, e.g. "Ctrl+Alt+D" (DESIGN3.md §B). Persisted. */
  hotkey?: string | null;

  /** Transient — never persisted to disk. */
  lastResult?: TweakResult | null;
}

/* ------------------------------------------------------------------ */
/* v0.3 — Built-in tweaks (see DESIGN3.md §A)                          */
/* ------------------------------------------------------------------ */

export type BuiltinId = "smart_lid" | "caffeine" | "screen_curtain" | "projection";

/** Mirror of the Rust `BuiltinTweak` payload (serde camelCase) — see DESIGN3.md. */
export interface BuiltinTweak {
  id: BuiltinId;
  enabled: boolean;
  /** Persisted in settings.json. */
  pinToTray: boolean;
  /** e.g. "Ctrl+Alt+D"; persisted in settings.json. */
  hotkey: string | null;
  /** Transient — never persisted. */
  lastResult?: TweakResult | null;
}

/** Display metadata for built-ins — frontend constants, never persisted. */
export interface BuiltinInfo {
  name: string;
  description: string;
  icon: GlyphKey;
}

export const BUILTIN_INFO: Record<BuiltinId, BuiltinInfo> = {
  smart_lid: {
    name: "Smart Lid",
    description:
      "Keep the TV playing when you close the lid. Automatically switches back to Sleep when no screen is connected.",
    icon: "bolt",
  },
  caffeine: {
    name: "Caffeine",
    description: "Keep the PC and screen awake, even without activity.",
    icon: "sun",
  },
  screen_curtain: {
    name: "Screen curtain",
    description:
      "Turns the laptop screen black without touching the display setup — the TV keeps playing, nothing resizes. Leave the lid open.",
    icon: "moon",
  },
  projection: {
    name: "Watch on TV",
    description:
      "Second-screen-only: the TV takes over at its native resolution. With this on, closing the lid causes no adjustment at all. Turn off to return to Duplicate.",
    icon: "display",
  },
};

/** Card order on the Tweaks page (matches the tray order — DESIGN3.md §E). */
export const BUILTIN_ORDER: BuiltinId[] = [
  "smart_lid",
  "caffeine",
  "screen_curtain",
  "projection",
];

/* ------------------------------------------------------------------ */
/* v0.2 — Appearance (see DESIGN2.md §B)                               */
/* ------------------------------------------------------------------ */

export type Backdrop = "mica" | "acrylic" | "solid";
export type ThemeMode = "dark" | "light";

export type TrayIconSetting =
  | { type: "default" }
  | { type: "dot"; color: string }
  | { type: "custom"; path: string };

/** Mirror of the Rust `Appearance` struct (serde camelCase). */
export interface Appearance {
  accent: string;
  bgTint: string;
  /** 0.3–1.0 */
  bgOpacity: number;
  backdrop: Backdrop;
  mode: ThemeMode;
  /** px, 0–20, cards. */
  cornerRadius: number;
  /** 0.85–1.25 */
  fontScale: number;
  trayIcon: TrayIconSetting;
}
