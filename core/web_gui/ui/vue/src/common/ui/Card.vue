<script setup lang="ts">
// A card with a heading; the body is the slot.
defineProps<{ title: string }>();
</script>

<template>
  <div class="card ui-card">
    <h2 class="ui-card-title">{{ title }}</h2>
    <slot />
  </div>
</template>
