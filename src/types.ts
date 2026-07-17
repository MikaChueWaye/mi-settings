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

export type Page = "power" | "tweaks" | "appearance" | "general";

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

  /** Transient — never persisted to disk. */
  lastResult?: TweakResult | null;
}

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
