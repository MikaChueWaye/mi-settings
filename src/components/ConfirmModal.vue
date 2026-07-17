<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";

withDefaults(
  defineProps<{
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
  }>(),
  { confirmLabel: "Confirm", danger: false },
);

const emit = defineEmits<{
  (e: "confirm"): void;
  (e: "cancel"): void;
}>();

const confirmBtn = ref<HTMLButtonElement | null>(null);

// Capture phase + stopPropagation so an underlying modal (e.g. the tweak
// editor) doesn't also react to the same Escape press.
function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.stopPropagation();
    emit("cancel");
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown, true);
  confirmBtn.value?.focus();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown, true);
});
</script>

<template>
  <Teleport to="body">
    <div class="modal-overlay" @mousedown.self="emit('cancel')">
      <div class="modal-card confirm-card" role="dialog" aria-modal="true" :aria-label="title">
        <h3 class="confirm-title">{{ title }}</h3>
        <p class="confirm-message">{{ message }}</p>
        <div class="confirm-actions">
          <button class="btn-ghost" type="button" @click="emit('cancel')">Cancel</button>
          <button
            ref="confirmBtn"
            class="btn-primary"
            :class="{ danger }"
            type="button"
            @click="emit('confirm')"
          >
            {{ confirmLabel }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.confirm-card {
  width: min(380px, calc(100vw - 48px));
  padding: 20px;
}

.confirm-title {
  font-size: 1.071rem;
  font-weight: 600;
}

.confirm-message {
  margin-top: 8px;
  font-size: 0.929rem;
  line-height: 1.5;
  color: var(--muted);
}

.confirm-actions {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
