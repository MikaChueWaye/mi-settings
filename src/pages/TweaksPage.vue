<script setup lang="ts">
import { computed, ref } from "vue";
import { useStatus } from "../composables/useStatus";
import { useBuiltins } from "../composables/useBuiltins";
import { useTweaks } from "../composables/useTweaks";
import IconGlyph from "../components/IconGlyph.vue";
import ToggleSwitch from "../components/ToggleSwitch.vue";
import SelectMenu from "../components/SelectMenu.vue";
import SettingCard from "../components/SettingCard.vue";
import StatusPill from "../components/StatusPill.vue";
import TweakEditor from "../components/TweakEditor.vue";
import BuiltinEditor from "../components/BuiltinEditor.vue";
import ConfirmModal from "../components/ConfirmModal.vue";
import { BUILTIN_INFO, BUILTIN_ORDER } from "../types";
import type { BuiltinTweak, CustomTweak, SelectOption } from "../types";

// Pill + lid-action select stay on `status` (v1 wording/logic, unchanged);
// Smart Lid & Caffeine toggles now go through the builtins channel.
const { status, setLidAction } = useStatus();
const { builtins, setEnabled } = useBuiltins();
const { tweaks, setTweakEnabled, deleteTweak } = useTweaks();

/* ------------------------------------------------------------------ */
/* Status pill + lid action — exact v1 semantics (old Power page)      */
/* ------------------------------------------------------------------ */

const lidOptions: SelectOption[] = [
  { value: 0, label: "Do nothing" },
  { value: 1, label: "Sleep" },
  { value: 2, label: "Hibernate" },
  { value: 3, label: "Shut down" },
];

const actionVerbs: Record<number, string> = {
  0: "do nothing",
  1: "sleep the PC",
  2: "hibernate the PC",
  3: "shut down the PC",
};

const pillActive = computed(() => (status.value?.externalDisplays ?? 0) > 0);

const pillText = computed(() => {
  const s = status.value;
  if (!s) return "Connecting to the Mi-Settings service…";
  if (s.smartLid) {
    return s.externalDisplays > 0
      ? "External display connected — lid closes safely"
      : "No external display — lid will sleep the PC";
  }
  const prefix =
    s.externalDisplays > 0 ? "External display connected" : "No external display";
  const verb = actionVerbs[s.lidActionAc] ?? "sleep the PC";
  return `${prefix} — closing the lid will ${verb}`;
});

/* ------------------------------------------------------------------ */
/* Built-in section rows                                               */
/* ------------------------------------------------------------------ */

/** `b === null` renders the config-only "When I close the lid" card. */
interface BuiltinRow {
  key: string;
  b: BuiltinTweak | null;
}

const builtinRows = computed<BuiltinRow[]>(() => {
  const list = builtins.value ?? [];
  const ordered = BUILTIN_ORDER.map((id) => list.find((b) => b.id === id)).filter(
    (b): b is BuiltinTweak => b !== undefined,
  );
  const rows: BuiltinRow[] = ordered.map((b) => ({ key: b.id, b }));
  // The lid-action card sits directly under Smart Lid's card (first while loading).
  const smartIdx = rows.findIndex((r) => r.b?.id === "smart_lid");
  rows.splice(smartIdx + 1, 0, { key: "lid_action", b: null });
  return rows;
});

const editingBuiltin = ref<BuiltinTweak | null>(null);

/* ------------------------------------------------------------------ */
/* Custom tweaks (unchanged v0.2 flows)                                */
/* ------------------------------------------------------------------ */

const editorOpen = ref(false);
const editing = ref<CustomTweak | null>(null);
const deleting = ref<CustomTweak | null>(null);

function openNew(): void {
  editing.value = null;
  editorOpen.value = true;
}

function openEdit(tweak: CustomTweak): void {
  editing.value = tweak;
  editorOpen.value = true;
}

function closeEditor(): void {
  editorOpen.value = false;
  editing.value = null;
}

const deleteMessage = computed(() =>
  deleting.value
    ? `"${deleting.value.name}" will be removed. This can't be undone.`
    : "",
);

function confirmDelete(): void {
  const tweak = deleting.value;
  deleting.value = null;
  if (tweak) void deleteTweak(tweak.id);
}
</script>

<template>
  <div class="page">
    <div class="header-row">
      <h2 class="page-title">Tweaks</h2>
      <button class="btn-primary" type="button" @click="openNew">
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <path d="M12 5v14M5 12h14" />
        </svg>
        <span>New tweak</span>
      </button>
    </div>

    <StatusPill :active="pillActive" :text="pillText" />

    <h3 class="section-label section-head">Built-in</h3>

    <div class="cards">
      <template v-for="row in builtinRows" :key="row.key">
        <section v-if="row.b" class="tweak-card">
          <span class="tweak-icon">
            <IconGlyph :name="BUILTIN_INFO[row.b.id].icon" :size="16" />
          </span>

          <div class="tweak-text">
            <h3 class="tweak-name">{{ BUILTIN_INFO[row.b.id].name }}</h3>
            <p class="tweak-caption wrap">{{ BUILTIN_INFO[row.b.id].description }}</p>
          </div>

          <div class="tweak-controls">
            <span
              v-if="row.b.lastResult"
              class="result-dot"
              :class="row.b.lastResult.ok ? 'ok' : 'fail'"
              :title="row.b.lastResult.message"
            ></span>

            <svg
              v-if="row.b.pinToTray"
              class="pin"
              width="12"
              height="12"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M12 17v5" />
              <path
                d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
              />
            </svg>

            <span v-if="row.b.hotkey" class="hotkey-chip">{{ row.b.hotkey }}</span>

            <ToggleSwitch
              :model-value="row.b.enabled"
              @update:model-value="(v: boolean) => setEnabled(row.b!.id, v)"
            />

            <button
              class="icon-btn"
              type="button"
              :aria-label="`Configure ${BUILTIN_INFO[row.b.id].name}`"
              @click="editingBuiltin = row.b"
            >
              <svg
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z" />
              </svg>
            </button>
          </div>
        </section>

        <SettingCard
          v-else
          title="When I close the lid"
          caption="Applies when plugged in and on battery."
        >
          <template #extra>
            <span v-if="status?.smartLid" class="hint">Managed by Smart Lid</span>
          </template>
          <SelectMenu
            :model-value="status?.lidActionAc ?? 1"
            :options="lidOptions"
            :disabled="!status || status.smartLid"
            @update:model-value="setLidAction"
          />
        </SettingCard>
      </template>
    </div>

    <h3 class="section-label section-head">Custom</h3>

    <div v-if="tweaks && tweaks.length === 0" class="empty">
      No custom tweaks yet — create your first one.
    </div>

    <div v-else-if="tweaks" class="cards">
      <section v-for="tweak in tweaks" :key="tweak.id" class="tweak-card">
        <span class="tweak-icon">
          <IconGlyph :name="tweak.icon" :size="16" />
        </span>

        <div class="tweak-text">
          <h3 class="tweak-name">{{ tweak.name }}</h3>
          <p v-if="tweak.description" class="tweak-caption">{{ tweak.description }}</p>
        </div>

        <div class="tweak-controls">
          <span
            v-if="tweak.lastResult"
            class="result-dot"
            :class="tweak.lastResult.ok ? 'ok' : 'fail'"
            :title="tweak.lastResult.message"
          ></span>

          <svg
            v-if="tweak.pinToTray"
            class="pin"
            width="12"
            height="12"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M12 17v5" />
            <path
              d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
            />
          </svg>

          <span v-if="tweak.hotkey" class="hotkey-chip">{{ tweak.hotkey }}</span>

          <ToggleSwitch
            :model-value="tweak.enabled"
            @update:model-value="(v: boolean) => setTweakEnabled(tweak.id, v)"
          />

          <button
            class="icon-btn"
            type="button"
            :aria-label="`Edit ${tweak.name}`"
            @click="openEdit(tweak)"
          >
            <svg
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z" />
            </svg>
          </button>

          <button
            class="icon-btn"
            type="button"
            :aria-label="`Delete ${tweak.name}`"
            @click="deleting = tweak"
          >
            <svg
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M3 6h18" />
              <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
              <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
            </svg>
          </button>
        </div>
      </section>
    </div>

    <BuiltinEditor
      v-if="editingBuiltin"
      :builtin="editingBuiltin"
      @close="editingBuiltin = null"
    />

    <TweakEditor v-if="editorOpen" :tweak="editing" @close="closeEditor" />

    <ConfirmModal
      v-if="deleting"
      title="Delete tweak?"
      :message="deleteMessage"
      confirm-label="Delete"
      danger
      @cancel="deleting = null"
      @confirm="confirmDelete"
    />
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 16px;
}

.page-title {
  font-size: 1.286rem;
  font-weight: 600;
}

.section-head {
  display: block;
  margin: 24px 0 10px;
}

.empty {
  margin-top: 20px;
  text-align: center;
  font-size: 0.929rem;
  color: var(--muted);
}

.cards {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.tweak-card {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 14px 16px;
  background: var(--card-bg);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-card);
}

.tweak-icon {
  flex: 0 0 auto;
  width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-control);
  background: var(--control-bg);
  border: 1px solid var(--hairline);
  color: var(--accent);
}

.tweak-text {
  flex: 1;
  min-width: 0;
}

.tweak-name {
  font-size: 1rem;
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tweak-caption {
  margin-top: 2px;
  font-size: 0.893rem;
  line-height: 1.45;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Built-in descriptions are full sentences (v1 SettingCard captions wrapped). */
.tweak-caption.wrap {
  white-space: normal;
}

.tweak-controls {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
}

.result-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.result-dot.ok {
  background: var(--ok);
  box-shadow: 0 0 6px var(--ok);
}

.result-dot.fail {
  background: var(--danger);
  box-shadow: 0 0 6px var(--danger);
}

.pin {
  color: var(--muted);
}

.hotkey-chip {
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 0.786rem;
  color: var(--muted);
  padding: 2px 6px;
  background: var(--control-bg);
  border: 1px solid var(--hairline);
  border-radius: 5px;
  white-space: nowrap;
}

.hint {
  display: inline-flex;
  align-items: center;
  margin-top: 6px;
  font-size: 0.857rem;
  color: var(--accent);
}
</style>
