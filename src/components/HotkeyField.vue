<script setup lang="ts">
import { ref } from "vue";

/**
 * Hotkey capture field (DESIGN3.md §B/§C). Read-only input: focusing it
 * captures the next chord via keydown (preventDefault). Escape cancels,
 * Backspace clears, and a chord must include at least one modifier.
 * Renders/emits the backend format, e.g. "Ctrl+Alt+D".
 */
defineProps<{
  modelValue: string | null;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: string | null): void;
}>();

const capturing = ref(false);
const input = ref<HTMLInputElement | null>(null);

const LETTER_RE = /^Key([A-Z])$/;
const DIGIT_RE = /^Digit([0-9])$/;
const FKEY_RE = /^F([1-9]|1[0-2])$/;

/** Accepted final keys: letter, digit, F1–F12 (from event.code, layout-stable). */
function keyName(event: KeyboardEvent): string | null {
  const letter = LETTER_RE.exec(event.code);
  if (letter) return letter[1];
  const digit = DIGIT_RE.exec(event.code);
  if (digit) return digit[1];
  if (FKEY_RE.test(event.code)) return event.code;
  return null;
}

function onKeydown(event: KeyboardEvent): void {
  // Swallow everything while capturing — including Escape, so an enclosing
  // modal's Escape-to-close handler doesn't fire.
  event.preventDefault();
  event.stopPropagation();

  if (event.key === "Escape") {
    input.value?.blur(); // cancel — keep the current value
    return;
  }
  if (event.key === "Backspace") {
    emit("update:modelValue", null); // clear
    input.value?.blur();
    return;
  }

  const mods: string[] = [];
  if (event.ctrlKey) mods.push("Ctrl");
  if (event.altKey) mods.push("Alt");
  if (event.shiftKey) mods.push("Shift");
  if (event.metaKey) mods.push("Super");
  if (mods.length === 0) return; // ≥1 modifier required — keep capturing

  const key = keyName(event);
  if (!key) return; // modifier-only or unsupported key — keep capturing

  emit("update:modelValue", `${mods.join("+")}+${key}`);
  input.value?.blur();
}
</script>

<template>
  <input
    ref="input"
    class="hotkey-input"
    :class="{ capturing }"
    type="text"
    readonly
    :disabled="disabled"
    :value="capturing ? '' : (modelValue ?? '')"
    :placeholder="capturing ? 'Press a shortcut…' : 'None'"
    :title="capturing ? 'Escape cancels · Backspace clears' : 'Click to record a shortcut'"
    aria-label="Hotkey"
    @focus="capturing = true"
    @blur="capturing = false"
    @keydown="onKeydown"
  />
</template>

<style scoped>
.hotkey-input {
  width: 150px;
  padding: 5px 10px;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 0.857rem;
  color: var(--muted);
  background: var(--control-bg);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-control);
  text-align: center;
  cursor: pointer;
  user-select: none;
  transition: border-color var(--transition), background-color var(--transition);
}

.hotkey-input:hover:not(:disabled) {
  background: var(--control-hover);
}

.hotkey-input:focus {
  outline: none;
  border-color: var(--accent);
}

.hotkey-input.capturing::placeholder {
  color: var(--accent);
  opacity: 1;
}

.hotkey-input::placeholder {
  color: var(--muted);
  opacity: 0.6;
}

.hotkey-input:disabled {
  opacity: 0.45;
  cursor: default;
}
</style>
