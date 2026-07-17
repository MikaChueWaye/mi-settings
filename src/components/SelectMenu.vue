<script setup lang="ts" generic="T extends string | number">
import type { SelectOption } from "../types";

const props = defineProps<{
  modelValue: T;
  options: SelectOption<T>[];
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: T): void;
}>();

function onChange(event: Event): void {
  const raw = (event.target as HTMLSelectElement).value;
  const option = props.options.find((o) => String(o.value) === raw);
  if (option) emit("update:modelValue", option.value);
}
</script>

<template>
  <div class="select" :class="{ disabled }">
    <select :value="modelValue" :disabled="disabled" @change="onChange">
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <svg
      class="chevron"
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
      <path d="M6 9l6 6 6-6" />
    </svg>
  </div>
</template>

<style scoped>
.select {
  position: relative;
  display: inline-flex;
  align-items: center;
}

select {
  appearance: none;
  -webkit-appearance: none;
  min-width: 132px;
  padding: 6px 32px 6px 12px;
  font: inherit;
  font-size: 0.929rem;
  color: var(--text);
  background: var(--control-bg);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-control);
  cursor: pointer;
  transition: background-color var(--transition), border-color var(--transition);
}

select:hover:not(:disabled) {
  background: var(--control-hover);
}

select:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

select:disabled {
  opacity: 0.45;
  cursor: default;
}

select option {
  background: var(--menu-bg);
  color: var(--text);
}

.chevron {
  position: absolute;
  right: 10px;
  color: var(--muted);
  pointer-events: none;
  transition: opacity var(--transition);
}

.select.disabled .chevron {
  opacity: 0.45;
}
</style>
