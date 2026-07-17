<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { useTweaks } from "../composables/useTweaks";
import ConfirmModal from "./ConfirmModal.vue";
import HotkeyField from "./HotkeyField.vue";
import IconGlyph from "./IconGlyph.vue";
import SelectMenu from "./SelectMenu.vue";
import { GLYPH_KEYS } from "../types";
import type {
  CustomTweak,
  GlyphKey,
  RegRoot,
  RegType,
  SelectOption,
  TriggerType,
  TweakAction,
  TweakKind,
  TweakResult,
  TweakSide,
  TweakTrigger,
} from "../types";

const props = defineProps<{
  /** The tweak being edited, or null to create a new one. */
  tweak: CustomTweak | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const { upsertTweak, testTweak } = useTweaks();

/* ------------------------------------------------------------------ */
/* Draft state                                                         */
/* ------------------------------------------------------------------ */

interface Draft {
  name: string;
  description: string;
  icon: GlyphKey;
  kind: TweakKind;
  pinToTray: boolean;
  hotkey: string | null;
  // Script fields — the tweak itself (kind script) or the rule action.
  onScript: string;
  offScript: string;
  // Registry fields — the tweak itself (kind registry) or the rule action.
  regRoot: RegRoot;
  regPath: string;
  regValueName: string;
  regType: RegType;
  onData: string;
  offData: string;
  // Rule fields.
  triggerType: TriggerType;
  process: string;
  start: string;
  end: string;
  actionKind: "script" | "registry";
}

function draftFrom(t: CustomTweak | null): Draft {
  const d: Draft = {
    name: "",
    description: "",
    icon: "sparkles",
    kind: "script",
    pinToTray: false,
    hotkey: null,
    onScript: "",
    offScript: "",
    regRoot: "HKCU",
    regPath: "",
    regValueName: "",
    regType: "dword",
    onData: "1",
    offData: "0",
    triggerType: "externalDisplay",
    process: "",
    start: "21:00",
    end: "07:00",
    actionKind: "script",
  };
  if (!t) return d;

  d.name = t.name;
  d.description = t.description ?? "";
  d.icon = t.icon;
  d.kind = t.kind;
  d.pinToTray = t.pinToTray;
  d.hotkey = t.hotkey ?? null;

  if (t.kind === "rule") {
    const trigger = t.trigger;
    if (trigger) {
      d.triggerType = trigger.type;
      if (trigger.type === "processRunning") d.process = trigger.process;
      if (trigger.type === "timeWindow") {
        d.start = trigger.start;
        d.end = trigger.end;
      }
    }
    const action = t.action;
    if (action) {
      d.actionKind = action.kind;
      if (action.kind === "script") {
        d.onScript = action.onScript;
        d.offScript = action.offScript;
      } else {
        d.regRoot = action.regRoot;
        d.regPath = action.regPath;
        d.regValueName = action.regValueName;
        d.regType = action.regType;
        d.onData = action.onData;
        d.offData = action.offData;
      }
    }
  } else if (t.kind === "script") {
    d.onScript = t.onScript ?? "";
    d.offScript = t.offScript ?? "";
  } else {
    d.regRoot = t.regRoot ?? "HKCU";
    d.regPath = t.regPath ?? "";
    d.regValueName = t.regValueName ?? "";
    d.regType = t.regType ?? "dword";
    d.onData = t.onData ?? "1";
    d.offData = t.offData ?? "0";
  }
  return d;
}

const draft = reactive(draftFrom(props.tweak));
const initialSnapshot = JSON.stringify(draft);
const isEditing = props.tweak !== null;
const dirty = computed(() => JSON.stringify(draft) !== initialSnapshot);

const kindTabs: { value: TweakKind; label: string }[] = [
  { value: "script", label: "Script" },
  { value: "registry", label: "Registry" },
  { value: "rule", label: "Rule" },
];

const actionTabs: { value: "script" | "registry"; label: string }[] = [
  { value: "script", label: "Script" },
  { value: "registry", label: "Registry" },
];

const rootOptions: SelectOption<RegRoot>[] = [
  { value: "HKCU", label: "HKCU" },
  { value: "HKLM", label: "HKLM" },
];

const typeOptions: SelectOption<RegType>[] = [
  { value: "dword", label: "DWORD" },
  { value: "string", label: "String" },
];

const triggerOptions: SelectOption<TriggerType>[] = [
  { value: "externalDisplay", label: "External display connected" },
  { value: "onBattery", label: "On battery" },
  { value: "processRunning", label: "Process running" },
  { value: "timeWindow", label: "Time window" },
];

function setKind(kind: TweakKind): void {
  if (!isEditing) draft.kind = kind;
}

const showScriptFields = computed(
  () =>
    draft.kind === "script" || (draft.kind === "rule" && draft.actionKind === "script"),
);
const showRegistryFields = computed(
  () =>
    draft.kind === "registry" ||
    (draft.kind === "rule" && draft.actionKind === "registry"),
);

/* ------------------------------------------------------------------ */
/* Validation (per DESIGN2.md: name non-empty, kind fields coherent)   */
/* ------------------------------------------------------------------ */

const DWORD_DEC_RE = /^\d+$/;
const DWORD_HEX_RE = /^0x[0-9a-f]{1,8}$/i;
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;

/** Same rule as the backend's `registry::parse_dword`: decimal or 0x hex u32. */
function isDwordValue(raw: string): boolean {
  const value = raw.trim();
  if (DWORD_HEX_RE.test(value)) return true;
  return DWORD_DEC_RE.test(value) && Number(value) <= 0xffffffff;
}

const nameTouched = ref(false);
const nameValid = computed(() => draft.name.trim().length > 0);

/** Same rule as the backend: at least one of the ON/OFF scripts non-empty. */
const scriptValid = computed(
  () => draft.onScript.trim().length > 0 || draft.offScript.trim().length > 0,
);

const registryDataValid = computed(
  () =>
    draft.regType !== "dword" ||
    (isDwordValue(draft.onData) && isDwordValue(draft.offData)),
);

const registryValid = computed(
  () =>
    draft.regPath.trim().length > 0 &&
    draft.regValueName.trim().length > 0 &&
    registryDataValid.value,
);

const triggerValid = computed(() => {
  switch (draft.triggerType) {
    case "processRunning":
      return draft.process.trim().length > 0;
    case "timeWindow":
      return TIME_RE.test(draft.start) && TIME_RE.test(draft.end);
    default:
      return true;
  }
});

const actionValid = computed(() =>
  draft.actionKind === "script" ? scriptValid.value : registryValid.value,
);

const valid = computed(() => {
  if (!nameValid.value) return false;
  if (draft.kind === "script") return scriptValid.value;
  if (draft.kind === "registry") return registryValid.value;
  return triggerValid.value && actionValid.value;
});

/* ------------------------------------------------------------------ */
/* Build the CustomTweak payload                                       */
/* ------------------------------------------------------------------ */

function buildTrigger(): TweakTrigger {
  switch (draft.triggerType) {
    case "processRunning":
      return { type: "processRunning", process: draft.process.trim() };
    case "timeWindow":
      return { type: "timeWindow", start: draft.start, end: draft.end };
    case "onBattery":
      return { type: "onBattery" };
    default:
      return { type: "externalDisplay" };
  }
}

function scriptFields(): { onScript: string; offScript: string } {
  return { onScript: draft.onScript, offScript: draft.offScript };
}

function registryFields(): {
  regRoot: RegRoot;
  regPath: string;
  regValueName: string;
  regType: RegType;
  onData: string;
  offData: string;
} {
  return {
    regRoot: draft.regRoot,
    regPath: draft.regPath.trim(),
    regValueName: draft.regValueName.trim(),
    regType: draft.regType,
    onData: draft.onData.trim(),
    offData: draft.offData.trim(),
  };
}

function buildAction(): TweakAction {
  return draft.actionKind === "script"
    ? { kind: "script", ...scriptFields() }
    : { kind: "registry", ...registryFields() };
}

function buildTweak(): CustomTweak {
  const base: CustomTweak = {
    id: props.tweak?.id ?? "",
    name: draft.name.trim(),
    description: draft.description.trim(),
    icon: draft.icon,
    kind: draft.kind,
    pinToTray: draft.pinToTray,
    hotkey: draft.hotkey,
    enabled: props.tweak?.enabled ?? false,
    lastResult: null,
  };
  if (draft.kind === "script") return { ...base, ...scriptFields() };
  if (draft.kind === "registry") return { ...base, ...registryFields() };
  return { ...base, trigger: buildTrigger(), action: buildAction() };
}

/* ------------------------------------------------------------------ */
/* Test buttons                                                        */
/* ------------------------------------------------------------------ */

const testResults = reactive<{ on: TweakResult | null; off: TweakResult | null }>({
  on: null,
  off: null,
});
const testBusy = reactive<{ on: boolean; off: boolean }>({ on: false, off: false });

function canTest(side: TweakSide): boolean {
  const effectiveKind = draft.kind === "rule" ? draft.actionKind : draft.kind;
  if (effectiveKind === "script") {
    const script = side === "on" ? draft.onScript : draft.offScript;
    return script.trim().length > 0;
  }
  return registryValid.value;
}

async function runTest(side: TweakSide): Promise<void> {
  if (testBusy[side] || !canTest(side)) return;
  testBusy[side] = true;
  testResults[side] = null;
  try {
    const message = await testTweak(buildTweak(), side);
    testResults[side] = { ok: true, message: message || "OK" };
  } catch (err) {
    testResults[side] = { ok: false, message: String(err) };
  } finally {
    testBusy[side] = false;
  }
}

/* ------------------------------------------------------------------ */
/* Save / close                                                        */
/* ------------------------------------------------------------------ */

const saving = ref(false);
const saveError = ref("");

async function save(): Promise<void> {
  if (!valid.value || saving.value) return;
  saving.value = true;
  saveError.value = "";
  try {
    await upsertTweak(buildTweak());
    emit("close");
  } catch (err) {
    saveError.value = String(err);
  } finally {
    saving.value = false;
  }
}

const showDiscard = ref(false);

function requestClose(): void {
  if (dirty.value) showDiscard.value = true;
  else emit("close");
}

function onKeydown(event: KeyboardEvent): void {
  // The discard ConfirmModal handles Escape itself (capture + stop).
  if (event.key === "Escape" && !showDiscard.value) requestClose();
}

const nameInput = ref<HTMLInputElement | null>(null);

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  void nextTick(() => nameInput.value?.focus());
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <Teleport to="body">
    <div class="modal-overlay" @mousedown.self="requestClose">
      <div class="modal-card editor" role="dialog" aria-modal="true" aria-label="Tweak editor">
        <header class="editor-header">
          <h3 class="editor-title">{{ isEditing ? "Edit tweak" : "New tweak" }}</h3>
          <button class="icon-btn" type="button" aria-label="Close" @click="requestClose">
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" aria-hidden="true">
              <path
                d="M2.5 2.5l7 7M9.5 2.5l-7 7"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
              />
            </svg>
          </button>
        </header>

        <div class="editor-body">
          <div class="field">
            <label class="field-label" for="tw-name">Name</label>
            <input
              id="tw-name"
              ref="nameInput"
              v-model="draft.name"
              class="field-input"
              placeholder="Hide desktop icons"
              maxlength="80"
              @blur="nameTouched = true"
            />
            <span v-if="nameTouched && !nameValid" class="field-error">Name is required.</span>
          </div>

          <div class="field">
            <label class="field-label" for="tw-desc">Description</label>
            <input
              id="tw-desc"
              v-model="draft.description"
              class="field-input"
              placeholder="Optional caption shown under the name"
              maxlength="160"
            />
          </div>

          <div class="field">
            <span class="field-label">Icon</span>
            <div class="icon-grid" role="radiogroup" aria-label="Icon">
              <button
                v-for="glyph in GLYPH_KEYS"
                :key="glyph"
                type="button"
                class="icon-cell"
                :class="{ active: draft.icon === glyph }"
                role="radio"
                :aria-checked="draft.icon === glyph"
                :aria-label="glyph"
                @click="draft.icon = glyph"
              >
                <IconGlyph :name="glyph" :size="16" />
              </button>
            </div>
          </div>

          <div class="field">
            <span class="field-label">Kind</span>
            <div class="segmented">
              <button
                v-for="tab in kindTabs"
                :key="tab.value"
                type="button"
                :class="{ active: draft.kind === tab.value }"
                :disabled="isEditing && draft.kind !== tab.value"
                @click="setKind(tab.value)"
              >
                {{ tab.label }}
              </button>
            </div>
            <span v-if="isEditing" class="field-hint">
              The kind can't be changed on an existing tweak.
            </span>
          </div>

          <template v-if="draft.kind === 'rule'">
            <div class="field">
              <span class="field-label">Trigger</span>
              <SelectMenu
                :model-value="draft.triggerType"
                :options="triggerOptions"
                @update:model-value="draft.triggerType = $event"
              />
            </div>

            <div v-if="draft.triggerType === 'processRunning'" class="field">
              <label class="field-label" for="tw-process">Process name</label>
              <input
                id="tw-process"
                v-model="draft.process"
                class="field-input"
                placeholder="vlc.exe"
                spellcheck="false"
              />
            </div>

            <div v-if="draft.triggerType === 'timeWindow'" class="field-row">
              <div class="field">
                <label class="field-label" for="tw-start">From</label>
                <input id="tw-start" v-model="draft.start" class="field-input time-input" type="time" />
              </div>
              <div class="field">
                <label class="field-label" for="tw-end">To</label>
                <input id="tw-end" v-model="draft.end" class="field-input time-input" type="time" />
              </div>
              <span class="field-hint window-hint">Wraps midnight when From is later than To.</span>
            </div>

            <div class="action-head">
              <span class="section-label">Action</span>
              <div class="segmented">
                <button
                  v-for="tab in actionTabs"
                  :key="tab.value"
                  type="button"
                  :class="{ active: draft.actionKind === tab.value }"
                  @click="draft.actionKind = tab.value"
                >
                  {{ tab.label }}
                </button>
              </div>
            </div>
          </template>

          <template v-if="showScriptFields">
            <div class="field">
              <div class="field-head">
                <label class="field-label" for="tw-on-script">When turned ON</label>
                <button
                  class="btn-ghost btn-small"
                  type="button"
                  :disabled="testBusy.on || !canTest('on')"
                  @click="runTest('on')"
                >
                  {{ testBusy.on ? "Testing…" : "Test" }}
                </button>
              </div>
              <textarea
                id="tw-on-script"
                v-model="draft.onScript"
                class="field-textarea"
                rows="4"
                spellcheck="false"
                placeholder="# PowerShell — runs when the tweak turns on"
              ></textarea>
              <span v-if="testResults.on" class="test-result" :class="testResults.on.ok ? 'ok' : 'fail'">
                {{ testResults.on.message }}
              </span>
            </div>

            <div class="field">
              <div class="field-head">
                <label class="field-label" for="tw-off-script">When turned OFF</label>
                <button
                  class="btn-ghost btn-small"
                  type="button"
                  :disabled="testBusy.off || !canTest('off')"
                  @click="runTest('off')"
                >
                  {{ testBusy.off ? "Testing…" : "Test" }}
                </button>
              </div>
              <textarea
                id="tw-off-script"
                v-model="draft.offScript"
                class="field-textarea"
                rows="4"
                spellcheck="false"
                placeholder="# PowerShell — runs when the tweak turns off"
              ></textarea>
              <span v-if="testResults.off" class="test-result" :class="testResults.off.ok ? 'ok' : 'fail'">
                {{ testResults.off.message }}
              </span>
            </div>
          </template>

          <template v-if="showRegistryFields">
            <div class="field-row">
              <div class="field">
                <span class="field-label">Root</span>
                <SelectMenu
                  :model-value="draft.regRoot"
                  :options="rootOptions"
                  @update:model-value="draft.regRoot = $event"
                />
                <span class="field-hint">HKLM usually needs admin</span>
              </div>
              <div class="field grow">
                <label class="field-label" for="tw-reg-path">Path</label>
                <input
                  id="tw-reg-path"
                  v-model="draft.regPath"
                  class="field-input"
                  placeholder="Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"
                  spellcheck="false"
                />
              </div>
            </div>

            <div class="field-row">
              <div class="field grow">
                <label class="field-label" for="tw-reg-value">Value name</label>
                <input
                  id="tw-reg-value"
                  v-model="draft.regValueName"
                  class="field-input"
                  placeholder="NoDesktop"
                  spellcheck="false"
                />
              </div>
              <div class="field">
                <span class="field-label">Type</span>
                <SelectMenu
                  :model-value="draft.regType"
                  :options="typeOptions"
                  @update:model-value="draft.regType = $event"
                />
              </div>
            </div>

            <div class="field-row">
              <div class="field grow">
                <label class="field-label" for="tw-on-data">ON data</label>
                <input
                  id="tw-on-data"
                  v-model="draft.onData"
                  class="field-input"
                  spellcheck="false"
                />
                <span
                  v-if="draft.regType === 'dword' && !isDwordValue(draft.onData)"
                  class="field-error"
                >
                  Must be an unsigned 32-bit number (decimal or 0x hex).
                </span>
              </div>
              <div class="field grow">
                <label class="field-label" for="tw-off-data">OFF data</label>
                <input
                  id="tw-off-data"
                  v-model="draft.offData"
                  class="field-input"
                  spellcheck="false"
                />
                <span
                  v-if="draft.regType === 'dword' && !isDwordValue(draft.offData)"
                  class="field-error"
                >
                  Must be an unsigned 32-bit number (decimal or 0x hex).
                </span>
              </div>
            </div>

            <div class="field">
              <div class="test-buttons">
                <button
                  class="btn-ghost btn-small"
                  type="button"
                  :disabled="testBusy.on || !canTest('on')"
                  @click="runTest('on')"
                >
                  {{ testBusy.on ? "Testing…" : "Test ON" }}
                </button>
                <button
                  class="btn-ghost btn-small"
                  type="button"
                  :disabled="testBusy.off || !canTest('off')"
                  @click="runTest('off')"
                >
                  {{ testBusy.off ? "Testing…" : "Test OFF" }}
                </button>
              </div>
              <span v-if="testResults.on" class="test-result" :class="testResults.on.ok ? 'ok' : 'fail'">
                ON — {{ testResults.on.message }}
              </span>
              <span v-if="testResults.off" class="test-result" :class="testResults.off.ok ? 'ok' : 'fail'">
                OFF — {{ testResults.off.message }}
              </span>
            </div>
          </template>

          <p v-if="saveError" class="save-error">{{ saveError }}</p>
        </div>

        <footer class="editor-footer">
          <div class="footer-config">
            <label class="pin-check">
              <input v-model="draft.pinToTray" type="checkbox" />
              <span>Pin to tray</span>
            </label>
            <div class="hotkey-wrap">
              <span class="hotkey-label">Hotkey</span>
              <HotkeyField v-model="draft.hotkey" />
            </div>
          </div>
          <div class="footer-actions">
            <button class="btn-ghost" type="button" @click="requestClose">Cancel</button>
            <button
              class="btn-primary"
              type="button"
              :disabled="!valid || saving"
              @click="save"
            >
              {{ saving ? "Saving…" : "Save" }}
            </button>
          </div>
        </footer>
      </div>

      <ConfirmModal
        v-if="showDiscard"
        title="Discard changes?"
        message="Your edits to this tweak will be lost."
        confirm-label="Discard"
        danger
        @cancel="showDiscard = false"
        @confirm="emit('close')"
      />
    </div>
  </Teleport>
</template>

<style scoped>
.editor {
  width: min(560px, calc(100vw - 48px));
  max-height: min(660px, calc(100vh - 64px));
  display: flex;
  flex-direction: column;
}

.editor-header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 20px 10px;
}

.editor-title {
  font-size: 1.071rem;
  font-weight: 600;
}

.editor-body {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 20px 18px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.field {
  min-width: 0;
}

.field.grow {
  flex: 1;
}

.field-row {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  flex-wrap: wrap;
}

.field-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 5px;
}

.field-head .field-label {
  margin-bottom: 0;
}

.icon-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.icon-cell {
  width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-control);
  border: 1px solid var(--hairline);
  background: var(--control-bg);
  color: var(--muted);
  transition: background-color var(--transition), color var(--transition),
    border-color var(--transition);
}

.icon-cell:hover {
  color: var(--text);
  background: var(--control-hover);
}

.icon-cell.active {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent);
}

.action-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-top: 6px;
  border-top: 1px solid var(--hairline);
}

.time-input {
  width: 110px;
}

.window-hint {
  flex-basis: 100%;
  margin-top: 0;
}

.test-buttons {
  display: flex;
  gap: 8px;
}

.test-result {
  display: block;
  margin-top: 6px;
  font-size: 0.821rem;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-word;
}

.test-result.ok {
  color: var(--ok);
}

.test-result.fail {
  color: var(--danger);
}

.save-error {
  font-size: 0.857rem;
  color: var(--danger);
  white-space: pre-wrap;
  word-break: break-word;
}

.editor-footer {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 20px;
  border-top: 1px solid var(--hairline);
}

.footer-config {
  display: flex;
  align-items: center;
  gap: 16px;
  min-width: 0;
}

.pin-check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 0.893rem;
  color: var(--muted);
  cursor: pointer;
  white-space: nowrap;
}

.hotkey-wrap {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.hotkey-label {
  font-size: 0.857rem;
  font-weight: 500;
  color: var(--muted);
}

.footer-actions {
  display: flex;
  gap: 8px;
}
</style>
