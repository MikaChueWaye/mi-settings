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

export type Page = "power" | "general";

export interface SelectOption {
  value: number;
  label: string;
}
