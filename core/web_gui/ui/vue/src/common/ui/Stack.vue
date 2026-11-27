<script setup lang="ts">
// Children one under another; the space between them is the `gap` only (no margins on the children).
withDefaults(defineProps<{ gap?: "s" | "m" | "l"; id?: string; hidden?: boolean }>(), { gap: "m", hidden: false });
</script>

<template>
  <div :id="id" :hidden="hidden" :class="['ui-stack', `ui-stack--${gap}`]"><slot /></div>
</template>
