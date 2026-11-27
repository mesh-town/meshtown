<script setup lang="ts">
// A form field: label, the control in the slot, a hint and an error line.
defineProps<{ label: string; forId: string; hint?: string; error?: string }>();
</script>

<template>
  <div class="ui-field">
    <label class="ui-field-label" :for="forId">{{ label }}</label>
    <slot />
    <p v-if="hint" class="hint ui-field-hint">{{ hint }}</p>
    <p v-if="error" class="ui-field-error" role="alert">{{ error }}</p>
  </div>
</template>
