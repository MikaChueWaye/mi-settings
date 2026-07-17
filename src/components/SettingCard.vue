<script setup lang="ts">
defineProps<{
  title: string;
  caption?: string;
}>();
</script>

<template>
  <section class="card">
    <div class="card-text">
      <h3 class="card-title">{{ title }}</h3>
      <p v-if="caption" class="card-caption">{{ caption }}</p>
      <slot name="extra" />
    </div>
    <div class="card-control">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 18px;
  background: var(--card-bg);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-card);
}

.card-title {
  font-size: 1rem;
  font-weight: 500;
}

.card-caption {
  margin-top: 4px;
  font-size: 0.893rem;
  line-height: 1.45;
  color: var(--muted);
}

.card-control {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
}
</style>
