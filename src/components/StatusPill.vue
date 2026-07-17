<script setup lang="ts">
defineProps<{
  active: boolean;
  text: string;
}>();
</script>

<template>
  <div class="pill" :class="{ active }">
    <span class="dot"></span>
    <span class="text">{{ text }}</span>
  </div>
</template>

<style scoped>
.pill {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  padding: 8px 14px;
  border-radius: 999px;
  background: var(--card-bg);
  border: 1px solid var(--hairline);
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #565c6b;
  transition: background-color var(--transition), box-shadow var(--transition);
}

.pill.active .dot {
  background: var(--accent);
  box-shadow: 0 0 8px rgba(122, 162, 255, 0.65);
}

.text {
  font-size: 13px;
  color: var(--muted);
  transition: color var(--transition);
}

.pill.active .text {
  color: var(--text);
}
</style>
