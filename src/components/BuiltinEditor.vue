<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { useBuiltins } from "../composables/useBuiltins";
import HotkeyField from "./HotkeyField.vue";
import IconGlyph from "./IconGlyph.vue";
import { BUILTIN_INFO } from "../types";
import type { BuiltinTweak } from "../types";

/**
 * Slim editor for a built-in tweak (DESIGN3.md §C): pin-to-tray checkbox +
 * hotkey capture field only. Saves via `configure_builtin`; a backend Err
 * (invalid/conflicting hotkey) is shown inline without closing the modal.
 */
const props = defineProps<{
  builtin: BuiltinTweak;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const { configure } = useBuiltins();

const info = BUILTIN_INFO[props.builtin.id];

const draft = reactive<{ pinToTray: boolean; hotkey: string | null }>({
  pinToTray: props.builtin.pinToTray,
  hotkey: props.builtin.hotkey,
});

const saving = ref(false);
const saveError = ref("");

async function save(): Promise<void> {
  if (saving.value) return;
  saving.value = true;
  saveError.value = "";
  try {
    await configure(props.builtin.id, draft.pinToTray, draft.hotkey);
    emit("close");
  } catch (err) {
    saveError.value = String(err);
  } finally {
    saving.value = false;
  }
}

// HotkeyField swallows Escape while capturing, so this only closes the modal
// when the capture field isn't focused.
function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") emit("close");
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <Teleport to="body">
    <div class="modal-overlay" @mousedown.self="emit('close')">
      <div
        class="modal-card builtin-editor"
        role="dialog"
        aria-modal="true"
        :aria-label="`Configure ${info.name}`"
      >
        <header class="editor-header">
          <span class="editor-icon">
            <IconGlyph :name="info.icon" :size="16" />
          </span>
          <h3 class="editor-title">{{ info.name }}</h3>
          <button class="icon-btn" type="button" aria-label="Close" @click="emit('close')">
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
          <label class="pin-check">
            <input v-model="draft.pinToTray" type="checkbox" />
            <span>Pin to tray</span>
          </label>

          <div class="hotkey-row">
            <span class="field-label hotkey-label">Hotkey</span>
            <HotkeyField v-model="draft.hotkey" />
          </div>

          <p v-if="saveError" class="save-error">{{ saveError }}</p>
        </div>

        <footer class="editor-footer">
          <button class="btn-ghost" type="button" @click="emit('close')">Cancel</button>
          <button class="btn-primary" type="button" :disabled="saving" @click="save">
            {{ saving ? "Saving…" : "Save" }}
          </button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.builtin-editor {
  width: min(380px, calc(100vw - 48px));
  display: flex;
  flex-direction: column;
}

.editor-header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 20px 10px;
}

.editor-icon {
  flex: 0 0 auto;
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-control);
  background: var(--control-bg);
  border: 1px solid var(--hairline);
  color: var(--accent);
}

.editor-title {
  flex: 1;
  min-width: 0;
  font-size: 1.071rem;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.editor-body {
  padding: 6px 20px 16px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.pin-check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 0.893rem;
  color: var(--muted);
  cursor: pointer;
}

.hotkey-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.hotkey-label {
  margin-bottom: 0;
}

.save-error {
  font-size: 0.857rem;
  color: var(--danger);
  white-space: pre-wrap;
  word-break: break-word;
}

.editor-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--hairline);
}
</style>
