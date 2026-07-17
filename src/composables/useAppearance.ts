import { ref } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Appearance } from "../types";

/** Defaults mirrored from the backend (DESIGN2.md §B). Used by "Reset to defaults". */
export const APPEARANCE_DEFAULTS: Appearance = {
  accent: "#7aa2ff",
  bgTint: "#0d0f14",
  bgOpacity: 0.72,
  backdrop: "mica",
  mode: "dark",
  cornerRadius: 12,
  fontScale: 1.0,
  trayIcon: { type: "default" },
};

/**
 * Singleton appearance state, same pattern as useStatus. `apply()` is the
 * single place that turns an `Appearance` into CSS variables on :root —
 * everything else in the app styles itself off those variables.
 */
const appearance: Ref<Appearance | null> = ref(null);
let initialized = false;
let debounceTimer: number | undefined;
let commitSeq = 0;

function hexToRgb(hex: string): { r: number; g: number; b: number } | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
}

function rgba(hex: string, alpha: number): string {
  const c = hexToRgb(hex);
  return c ? `rgba(${c.r}, ${c.g}, ${c.b}, ${alpha})` : hex;
}

/** Readable text color on top of the accent (dark ink on light accents, white on dark ones). */
function onAccentColor(hex: string): string {
  const c = hexToRgb(hex);
  if (!c) return "#0d0f14";
  const luminance = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255;
  return luminance > 0.55 ? "#0d0f14" : "#ffffff";
}

/** Mirrors `next` into state and onto :root CSS variables / attributes. */
function apply(next: Appearance): void {
  appearance.value = next;
  const root = document.documentElement;
  // Backdrop "solid" renders fully opaque; the stored bgOpacity is kept.
  const opacity = next.backdrop === "solid" ? 1 : next.bgOpacity;
  root.style.setProperty("--shell-bg", rgba(next.bgTint, opacity));
  root.style.setProperty("--accent", next.accent);
  root.style.setProperty("--accent-soft", rgba(next.accent, 0.12));
  root.style.setProperty("--accent-glow", rgba(next.accent, 0.65));
  root.style.setProperty("--on-accent", onAccentColor(next.accent));
  root.style.setProperty("--radius-card", `${next.cornerRadius}px`);
  root.style.fontSize = `${(14 * next.fontScale).toFixed(2)}px`;
  root.style.colorScheme = next.mode;
  root.dataset.theme = next.mode;
}

async function fetchInitial(): Promise<void> {
  try {
    apply(await invoke<Appearance>("get_appearance"));
  } catch {
    // Backend may not be ready yet — retry once after 500 ms.
    window.setTimeout(() => {
      invoke<Appearance>("get_appearance")
        .then(apply)
        .catch((err) => console.error("get_appearance failed after retry:", err));
    }, 500);
  }
}

function init(): void {
  if (initialized) return;
  initialized = true;
  void fetchInitial();
}

/** Persists immediately (discrete controls). Applies live, then applies the returned object. */
async function commit(next: Appearance): Promise<void> {
  if (debounceTimer !== undefined) {
    window.clearTimeout(debounceTimer);
    debounceTimer = undefined;
  }
  apply(next);
  const seq = ++commitSeq;
  try {
    const persisted = await invoke<Appearance>("set_appearance", { appearance: next });
    // Ignore stale responses if a newer change happened meanwhile.
    if (seq === commitSeq && debounceTimer === undefined) apply(persisted);
  } catch (err) {
    console.error("set_appearance failed:", err);
    // Resync with whatever the backend actually holds.
    invoke<Appearance>("get_appearance")
      .then((a) => {
        if (seq === commitSeq && debounceTimer === undefined) apply(a);
      })
      .catch(() => {});
  }
}

/** Applies live right away, persists after 250 ms of quiet (sliders). */
function commitDebounced(next: Appearance): void {
  apply(next);
  if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
  debounceTimer = window.setTimeout(() => {
    debounceTimer = undefined;
    void commit(next);
  }, 250);
}

export function useAppearance() {
  init();
  return { appearance, commit, commitDebounced };
}
