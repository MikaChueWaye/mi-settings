<script setup lang="ts">
const props = defineProps<{
  modelValue: boolean;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: boolean): void;
}>();

function toggle(): void {
  if (!props.disabled) emit("update:modelValue", !props.modelValue);
}
</script>

<template>
  <button
    class="toggle"
    :class="{ on: modelValue }"
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :disabled="disabled"
    @click="toggle"
  >
    <span class="knob"></span>
  </button>
</template>

<style scoped>
.toggle {
  position: relative;
  width: 44px;
  height: 24px;
  border-radius: 12px;
  background: var(--toggle-off);
  border: 1px solid var(--hairline);
  transition: background-color var(--transition), border-color var(--transition);
}

.toggle.on {
  background: var(--accent);
  border-color: transparent;
}

.toggle:disabled {
  opacity: 0.45;
}

.knob {
  position: absolute;
  top: 50%;
  left: 3px;
  width: 17px;
  height: 17px;
  border-radius: 50%;
  background: var(--text);
  transform: translateY(-50%);
  transition: transform var(--transition), background-color var(--transition);
}

.toggle.on .knob {
  background: var(--on-accent);
  transform: translate(20px, -50%);
}
</style>
