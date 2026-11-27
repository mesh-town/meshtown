<script setup lang="ts">
// A card with a heading; the body is the slot. `titleId` makes it a labelled region; `#title` replaces the plain title text.
// Without a title and a `#title` slot there is no heading (a card of plain content).
// `bare` — only the body in a plain block (the same content shown inside another card, no heading).
defineProps<{ title?: string; id?: string; titleId?: string; bare?: boolean }>();
</script>

<template>
  <div v-if="bare" :id="id"><slot /></div>
  <div v-else :id="id" class="card ui-card" :role="titleId ? 'region' : undefined" :aria-labelledby="titleId">
    <h2 v-if="title || $slots.title" :id="titleId" class="ui-card-title"><slot name="title">{{ title }}</slot></h2>
    <slot />
  </div>
</template>
