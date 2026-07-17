<script setup lang="ts">
import { computed } from "vue";
import { useStatus } from "../composables/useStatus";
import SettingCard from "../components/SettingCard.vue";
import ToggleSwitch from "../components/ToggleSwitch.vue";
import SelectMenu from "../components/SelectMenu.vue";
import StatusPill from "../components/StatusPill.vue";
import type { SelectOption } from "../types";

const { status, setSmartLid, setLidAction, setCaffeine } = useStatus();

const lidOptions: SelectOption[] = [
  { value: 0, label: "Do nothing" },
  { value: 1, label: "Sleep" },
  { value: 2, label: "Hibernate" },
  { value: 3, label: "Shut down" },
];

const actionVerbs: Record<number, string> = {
  0: "do nothing",
  1: "sleep the PC",
  2: "hibernate the PC",
  3: "shut down the PC",
};

const pillActive = computed(() => (status.value?.externalDisplays ?? 0) > 0);

const pillText = computed(() => {
  const s = status.value;
  if (!s) return "Connecting to the Mi-Settings service…";
  if (s.smartLid) {
    return s.externalDisplays > 0
      ? "External display connected — lid closes safely"
      : "No external display — lid will sleep the PC";
  }
  const prefix =
    s.externalDisplays > 0 ? "External display connected" : "No external display";
  const verb = actionVerbs[s.lidActionAc] ?? "sleep the PC";
  return `${prefix} — closing the lid will ${verb}`;
});
</script>

<template>
  <div class="page">
    <h2 class="page-title">Power</h2>

    <StatusPill :active="pillActive" :text="pillText" />

    <div class="cards">
      <SettingCard
        title="Smart Lid"
        caption="Keep the TV playing when you close the lid. Automatically switches back to Sleep when no screen is connected."
      >
        <ToggleSwitch
          :model-value="status?.smartLid ?? false"
          :disabled="!status"
          @update:model-value="setSmartLid"
        />
      </SettingCard>

      <SettingCard
        title="When I close the lid"
        caption="Applies when plugged in and on battery."
      >
        <template #extra>
          <span v-if="status?.smartLid" class="hint">Managed by Smart Lid</span>
        </template>
        <SelectMenu
          :model-value="status?.lidActionAc ?? 1"
          :options="lidOptions"
          :disabled="!status || status.smartLid"
          @update:model-value="setLidAction"
        />
      </SettingCard>

      <SettingCard
        title="Caffeine"
        caption="Keep the PC and screen awake, even without activity."
      >
        <ToggleSwitch
          :model-value="status?.caffeine ?? false"
          :disabled="!status"
          @update:model-value="setCaffeine"
        />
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

.hint {
  display: inline-flex;
  align-items: center;
  margin-top: 6px;
  font-size: 0.857rem;
  color: var(--accent);
}
</style>
