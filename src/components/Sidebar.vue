<script setup lang="ts">
import { onMounted, ref } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import type { Page } from "../types";

defineProps<{ active: Page }>();

const emit = defineEmits<{
  (e: "navigate", page: Page): void;
}>();

const version = ref("");

onMounted(async () => {
  try {
    version.value = `v${await getVersion()}`;
  } catch (err) {
    console.error("getVersion failed:", err);
  }
});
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
      :class="{ active: active === 'tweaks' }"
      type="button"
      @click="emit('navigate', 'tweaks')"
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
        <path
          d="m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72Z"
        />
        <path d="m14 7 3 3M5 6v4M19 14v4M10 2v2M7 8H3M21 16h-4M11 3H9" />
      </svg>
      <span>My Tweaks</span>
    </button>

    <button
      class="nav-item"
      :class="{ active: active === 'appearance' }"
      type="button"
      @click="emit('navigate', 'appearance')"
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
        <path
          d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"
        />
        <circle cx="13.5" cy="6.5" r="0.75" fill="currentColor" stroke="none" />
        <circle cx="17.5" cy="10.5" r="0.75" fill="currentColor" stroke="none" />
        <circle cx="8.5" cy="7.5" r="0.75" fill="currentColor" stroke="none" />
        <circle cx="6.5" cy="12.5" r="0.75" fill="currentColor" stroke="none" />
      </svg>
      <span>Appearance</span>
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

    <span v-if="version" class="version">{{ version }}</span>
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
  font-size: 0.964rem;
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
  font-size: 0.786rem;
  color: var(--muted);
  opacity: 0.7;
}
</style>
