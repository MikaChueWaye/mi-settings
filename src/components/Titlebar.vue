<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";

function minimize(): void {
  void getCurrentWindow().minimize();
}

function hide(): void {
  void getCurrentWindow().hide();
}
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <span class="brand-dot" data-tauri-drag-region></span>
      <span class="brand-name" data-tauri-drag-region>Mi-Settings</span>
    </div>
    <div class="window-buttons">
      <button class="win-btn" type="button" aria-label="Minimize" @click="minimize">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" aria-hidden="true">
          <path d="M1.5 6h9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
        </svg>
      </button>
      <button class="win-btn close" type="button" aria-label="Close" @click="hide">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" aria-hidden="true">
          <path
            d="M2.5 2.5l7 7M9.5 2.5l-7 7"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
          />
        </svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  height: 40px;
  flex: 0 0 40px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  border-bottom: 1px solid var(--hairline);
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 14px;
  height: 100%;
}

.brand-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent);
}

.brand-name {
  font-size: 0.929rem;
  font-weight: 500;
}

.window-buttons {
  display: flex;
  height: 100%;
}

.win-btn {
  width: 46px;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  transition: background-color var(--transition), color var(--transition);
}

.win-btn:hover {
  background: var(--hover);
  color: var(--text);
}

.win-btn.close:hover {
  background: rgba(232, 17, 35, 0.75);
  color: #ffffff;
}
</style>
