<script setup lang="ts">
import { onMounted, ref } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import { useStatus } from "../composables/useStatus";
import SettingCard from "../components/SettingCard.vue";
import ToggleSwitch from "../components/ToggleSwitch.vue";

const { status, setAutostart } = useStatus();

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
  <div class="page">
    <h2 class="page-title">General</h2>

    <div class="cards">
      <SettingCard
        title="Launch at startup"
        caption="Start Mi-Settings quietly in the tray when you log in."
      >
        <ToggleSwitch
          :model-value="status?.autostart ?? false"
          :disabled="!status"
          @update:model-value="setAutostart"
        />
      </SettingCard>

      <SettingCard title="About" caption="A minimalist Windows tweaks hub.">
        <span class="about">Mi-Settings {{ version }}</span>
      </SettingCard>
    </div>
  </div>
</template>

<style scoped>
.page-title {
  font-size: 1.286rem;
  font-weight: 600;
  margin-bottom: 16px;
}

.cards {
  margin-top: 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.about {
  font-size: 0.893rem;
  color: var(--muted);
}
</style>
