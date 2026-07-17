<script setup lang="ts">
import type { Page } from "../types";

defineProps<{ active: Page }>();

const emit = defineEmits<{
  (e: "navigate", page: Page): void;
}>();
</script>

<template>
  <nav class="sidebar">
    <button
      class="nav-item"
      :class="{ active: active === 'power' }"
      type="button"
      @click="emit('navigate', 'power')"
    >
      <svg
        width="16"
        height="16"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z" />
      </svg>
      <span>Power</span>
    </button>

    <button
      class="nav-item"
      :class="{ active: active === 'general' }"
      type="button"
      @click="emit('navigate', 'general')"
    >
      <svg
        width="16"
        height="16"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <line x1="4" y1="21" x2="4" y2="14" />
        <line x1="4" y1="10" x2="4" y2="3" />
        <line x1="12" y1="21" x2="12" y2="12" />
        <line x1="12" y1="8" x2="12" y2="3" />
        <line x1="20" y1="21" x2="20" y2="16" />
        <line x1="20" y1="12" x2="20" y2="3" />
        <line x1="1" y1="14" x2="7" y2="14" />
        <line x1="9" y1="8" x2="15" y2="8" />
        <line x1="17" y1="16" x2="23" y2="16" />
      </svg>
      <span>General</span>
    </button>

    <span class="version">v0.1.0</span>
  </nav>
</template>

<style scoped>
.sidebar {
  width: 190px;
  flex: 0 0 190px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 10px;
  border-right: 1px solid var(--hairline);
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-radius: var(--radius-control);
  color: var(--muted);
  font-size: 13.5px;
  text-align: left;
  transition: background-color var(--transition), color var(--transition);
}

.nav-item svg {
  flex: 0 0 auto;
}

.nav-item:hover {
  background: var(--hover);
  color: var(--text);
}

.nav-item.active {
  background: var(--accent-soft);
  color: var(--accent);
}

.version {
  margin-top: auto;
  padding: 8px 12px;
  font-size: 11px;
  color: var(--muted);
  opacity: 0.7;
}
</style>
