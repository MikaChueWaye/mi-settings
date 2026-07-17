<script setup lang="ts">
import { ref } from "vue";
import Titlebar from "./components/Titlebar.vue";
import Sidebar from "./components/Sidebar.vue";
import PowerPage from "./pages/PowerPage.vue";
import TweaksPage from "./pages/TweaksPage.vue";
import AppearancePage from "./pages/AppearancePage.vue";
import GeneralPage from "./pages/GeneralPage.vue";
import { useAppearance } from "./composables/useAppearance";
import type { Page } from "./types";

// Bootstrap theming at startup: loads appearance.json and mirrors it into
// the CSS variables the whole shell styles itself with.
useAppearance();

const page = ref<Page>("power");
</script>

<template>
  <div class="shell">
    <Titlebar />
    <div class="shell-body">
      <Sidebar :active="page" @navigate="page = $event" />
      <main class="content">
        <Transition name="page" mode="out-in">
          <PowerPage v-if="page === 'power'" />
          <TweaksPage v-else-if="page === 'tweaks'" />
          <AppearancePage v-else-if="page === 'appearance'" />
          <GeneralPage v-else />
        </Transition>
      </main>
    </div>
  </div>
</template>

<style scoped>
.shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--shell-bg);
  transition: background-color var(--transition);
}

.shell-body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.content {
  flex: 1;
  min-width: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 32px;
}

.content > * {
  max-width: 620px;
}

.page-enter-active,
.page-leave-active {
  transition: opacity var(--transition), transform var(--transition);
}

.page-enter-from,
.page-leave-to {
  opacity: 0;
  transform: translateY(4px);
}
</style>
