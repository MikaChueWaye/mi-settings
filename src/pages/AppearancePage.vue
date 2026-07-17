<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { APPEARANCE_DEFAULTS, useAppearance } from "../composables/useAppearance";
import SettingCard from "../components/SettingCard.vue";
import SelectMenu from "../components/SelectMenu.vue";
import ConfirmModal from "../components/ConfirmModal.vue";
import type { Appearance, Backdrop, SelectOption, ThemeMode } from "../types";

const { appearance, commit, commitDebounced } = useAppearance();

const ACCENT_PRESETS = [
  "#7aa2ff",
  "#38bdf8",
  "#5eead4",
  "#6ee7a0",
  "#f6c177",
  "#f97066",
  "#ff8fa3",
  "#c792ea",
];

const TINT_PRESETS = [
  "#0d0f14",
  "#0a1220",
  "#14101a",
  "#0f1710",
  "#171012",
  "#111114",
  "#f2f3f7",
  "#f7f2ea",
];

const backdropOptions: SelectOption<Backdrop>[] = [
  { value: "mica", label: "Mica" },
  { value: "acrylic", label: "Acrylic" },
  { value: "solid", label: "Solid" },
];

const modeTabs: { value: ThemeMode; label: string }[] = [
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
];

const trayTabs: { value: "default" | "dot" | "custom"; label: string }[] = [
  { value: "default", label: "Default" },
  { value: "dot", label: "Dot" },
  { value: "custom", label: "Custom" },
];

function patched(p: Partial<Appearance>): Appearance | null {
  const a = appearance.value;
  return a ? { ...a, ...p } : null;
}

/** Discrete controls — persist immediately. */
function commitPatch(p: Partial<Appearance>): void {
  const next = patched(p);
  if (next) void commit(next);
}

/** Sliders — live preview, debounced persist (250 ms). */
function slidePatch(p: Partial<Appearance>): void {
  const next = patched(p);
  if (next) commitDebounced(next);
}

function onOpacityInput(event: Event): void {
  slidePatch({ bgOpacity: Number((event.target as HTMLInputElement).value) });
}

function onRadiusInput(event: Event): void {
  slidePatch({ cornerRadius: Number((event.target as HTMLInputElement).value) });
}

function onFontScaleInput(event: Event): void {
  slidePatch({ fontScale: Number((event.target as HTMLInputElement).value) });
}

/* Free hex inputs -------------------------------------------------- */

const HEX_RE = /^#?[0-9a-fA-F]{6}$/;

function normalizeHex(raw: string): string | null {
  const value = raw.trim();
  if (!HEX_RE.test(value)) return null;
  return value.startsWith("#") ? value.toLowerCase() : `#${value.toLowerCase()}`;
}

const accentHex = ref("");
const tintHex = ref("");

watch(
  appearance,
  (a) => {
    if (a) {
      accentHex.value = a.accent;
      tintHex.value = a.bgTint;
    }
  },
  { immediate: true },
);

function applyAccentHex(): void {
  const hex = normalizeHex(accentHex.value);
  if (hex) commitPatch({ accent: hex });
  else accentHex.value = appearance.value?.accent ?? "";
}

function applyTintHex(): void {
  const hex = normalizeHex(tintHex.value);
  if (hex) commitPatch({ bgTint: hex });
  else tintHex.value = appearance.value?.bgTint ?? "";
}

/* Mode ------------------------------------------------------------- */

function setMode(mode: ThemeMode): void {
  const a = appearance.value;
  if (!a || a.mode === mode) return;
  const p: Partial<Appearance> = { mode };
  // Keep the shell readable: swap the tint when it still is the other
  // mode's default.
  if (mode === "light" && a.bgTint === "#0d0f14") p.bgTint = "#f2f3f7";
  if (mode === "dark" && a.bgTint === "#f2f3f7") p.bgTint = "#0d0f14";
  commitPatch(p);
}

/* Tray icon --------------------------------------------------------- */

const trayType = computed(() => appearance.value?.trayIcon.type ?? "default");

const trayDotColor = computed(() => {
  const tray = appearance.value?.trayIcon;
  return tray && tray.type === "dot" ? tray.color : appearance.value?.accent ?? "#7aa2ff";
});

const trayCustomName = computed(() => {
  const tray = appearance.value?.trayIcon;
  if (!tray || tray.type !== "custom") return "";
  return tray.path.split(/[\\/]/).pop() ?? tray.path;
});

function setTrayType(type: "default" | "dot" | "custom"): void {
  const a = appearance.value;
  if (!a || a.trayIcon.type === type) return;
  if (type === "default") commitPatch({ trayIcon: { type: "default" } });
  else if (type === "dot") commitPatch({ trayIcon: { type: "dot", color: a.accent } });
  else void pickTrayPng();
}

async function pickTrayPng(): Promise<void> {
  try {
    const file = await open({
      multiple: false,
      filters: [{ name: "Image", extensions: ["png"] }],
    });
    if (typeof file === "string" && file) {
      commitPatch({ trayIcon: { type: "custom", path: file } });
    }
  } catch (err) {
    console.error("open dialog failed:", err);
  }
}

/* Reset ------------------------------------------------------------- */

const showReset = ref(false);

function confirmReset(): void {
  showReset.value = false;
  void commit({ ...APPEARANCE_DEFAULTS });
}
</script>

<template>
  <div class="page">
    <h2 class="page-title">Appearance</h2>

    <div class="cards">
      <section class="block">
        <h3 class="block-title">Accent color</h3>
        <p class="block-caption">Used for highlights, toggles and focus rings.</p>
        <div class="swatch-row">
          <button
            v-for="color in ACCENT_PRESETS"
            :key="color"
            type="button"
            class="swatch"
            :style="{ background: color }"
            :class="{ active: appearance?.accent.toLowerCase() === color }"
            :disabled="!appearance"
            :aria-label="`Accent ${color}`"
            @click="commitPatch({ accent: color })"
          ></button>
          <input
            v-model="accentHex"
            class="field-input hex-input"
            maxlength="7"
            spellcheck="false"
            aria-label="Accent hex value"
            :disabled="!appearance"
            @keydown.enter="applyAccentHex"
            @blur="applyAccentHex"
          />
        </div>
      </section>

      <section class="block">
        <h3 class="block-title">Background tint</h3>
        <p class="block-caption">The color behind everything, blended over the backdrop.</p>
        <div class="swatch-row">
          <button
            v-for="color in TINT_PRESETS"
            :key="color"
            type="button"
            class="swatch"
            :style="{ background: color }"
            :class="{ active: appearance?.bgTint.toLowerCase() === color }"
            :disabled="!appearance"
            :aria-label="`Tint ${color}`"
            @click="commitPatch({ bgTint: color })"
          ></button>
          <input
            v-model="tintHex"
            class="field-input hex-input"
            maxlength="7"
            spellcheck="false"
            aria-label="Tint hex value"
            :disabled="!appearance"
            @keydown.enter="applyTintHex"
            @blur="applyTintHex"
          />
        </div>
      </section>

      <SettingCard
        title="Background opacity"
        caption="How much the backdrop shows through. Solid always renders opaque."
      >
        <div class="slider-row">
          <input
            class="slider"
            type="range"
            min="0.3"
            max="1"
            step="0.01"
            :value="appearance?.bgOpacity ?? 0.72"
            :disabled="!appearance"
            aria-label="Background opacity"
            @input="onOpacityInput"
          />
          <span class="slider-value">{{ Math.round((appearance?.bgOpacity ?? 0.72) * 100) }}%</span>
        </div>
      </SettingCard>

      <SettingCard title="Backdrop" caption="The window material behind the tint.">
        <SelectMenu
          :model-value="appearance?.backdrop ?? 'mica'"
          :options="backdropOptions"
          :disabled="!appearance"
          @update:model-value="(v: Backdrop) => commitPatch({ backdrop: v })"
        />
      </SettingCard>

      <SettingCard title="Mode" caption="Dark or light text and surfaces.">
        <div class="segmented">
          <button
            v-for="tab in modeTabs"
            :key="tab.value"
            type="button"
            :class="{ active: appearance?.mode === tab.value }"
            :disabled="!appearance"
            @click="setMode(tab.value)"
          >
            {{ tab.label }}
          </button>
        </div>
      </SettingCard>

      <SettingCard title="Corner radius" caption="Roundness of the setting cards.">
        <div class="slider-row">
          <input
            class="slider"
            type="range"
            min="0"
            max="20"
            step="1"
            :value="appearance?.cornerRadius ?? 12"
            :disabled="!appearance"
            aria-label="Corner radius"
            @input="onRadiusInput"
          />
          <span class="slider-value">{{ appearance?.cornerRadius ?? 12 }}px</span>
        </div>
      </SettingCard>

      <SettingCard title="Font scale" caption="Scales all text in the app.">
        <div class="slider-row">
          <input
            class="slider"
            type="range"
            min="0.85"
            max="1.25"
            step="0.05"
            :value="appearance?.fontScale ?? 1"
            :disabled="!appearance"
            aria-label="Font scale"
            @input="onFontScaleInput"
          />
          <span class="slider-value">×{{ (appearance?.fontScale ?? 1).toFixed(2) }}</span>
        </div>
      </SettingCard>

      <section class="block">
        <h3 class="block-title">Tray icon</h3>
        <p class="block-caption">The icon shown in the notification area.</p>
        <div class="tray-row">
          <div class="segmented">
            <button
              v-for="tab in trayTabs"
              :key="tab.value"
              type="button"
              :class="{ active: trayType === tab.value }"
              :disabled="!appearance"
              @click="setTrayType(tab.value)"
            >
              {{ tab.label }}
            </button>
          </div>

          <div v-if="trayType === 'dot'" class="swatch-row">
            <button
              v-for="color in ACCENT_PRESETS"
              :key="color"
              type="button"
              class="swatch small"
              :style="{ background: color }"
              :class="{ active: trayDotColor.toLowerCase() === color }"
              :aria-label="`Dot color ${color}`"
              @click="commitPatch({ trayIcon: { type: 'dot', color } })"
            ></button>
          </div>

          <div v-if="trayType === 'custom'" class="tray-custom">
            <button class="btn-ghost btn-small" type="button" @click="pickTrayPng">
              Choose PNG…
            </button>
            <span v-if="trayCustomName" class="tray-file" :title="trayCustomName">
              {{ trayCustomName }}
            </span>
          </div>
        </div>
      </section>

      <div class="reset-row">
        <button class="btn-ghost" type="button" :disabled="!appearance" @click="showReset = true">
          Reset to defaults
        </button>
      </div>
    </div>

    <ConfirmModal
      v-if="showReset"
      title="Reset appearance?"
      message="Accent, background, mode, sizing and tray icon go back to their defaults."
      confirm-label="Reset"
      danger
      @cancel="showReset = false"
      @confirm="confirmReset"
    />
  </div>
</template>

<style scoped>
.page-title {
  font-size: 1.286rem;
  font-weight: 600;
  margin-bottom: 16px;
}

.cards {
  margin-top: 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.block {
  padding: 16px 18px;
  background: var(--card-bg);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-card);
}

.block-title {
  font-size: 1rem;
  font-weight: 500;
}

.block-caption {
  margin-top: 4px;
  font-size: 0.893rem;
  line-height: 1.45;
  color: var(--muted);
}

.swatch-row {
  margin-top: 12px;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.swatch.small {
  width: 18px;
  height: 18px;
}

.hex-input {
  width: 92px;
  margin-left: 4px;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 0.857rem;
}

.slider-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.slider-value {
  min-width: 44px;
  text-align: right;
  font-size: 0.857rem;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.tray-row {
  margin-top: 12px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  align-items: flex-start;
}

.tray-row .swatch-row {
  margin-top: 0;
}

.tray-custom {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.tray-file {
  font-size: 0.857rem;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 260px;
}

.reset-row {
  margin-top: 8px;
}
</style>
