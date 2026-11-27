<script setup lang="ts">
// Children one under another; the space between them is the `gap` only (no margins on the children).
withDefaults(defineProps<{ gap?: "s" | "m" | "l"; id?: string }>(), { gap: "m" });
</script>

<template>
  <div :id="id" :class="['ui-stack', `ui-stack--${gap}`]"><slot /></div>
</template>
