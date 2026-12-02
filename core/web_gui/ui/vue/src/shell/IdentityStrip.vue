<script setup lang="ts">
// The identity strip: `identity` — `null | { cls, text, details? }`.
import type { IdentityStripView } from "./status-line.ts";
import { IDENTITY_DETAILS_LABEL } from "./shell-texts.ts";

withDefaults(defineProps<{ identity?: IdentityStripView | null }>(), { identity: null });
</script>

<template>
  <div id="identity-strip" class="identity-strip" :class="identity && identity.cls" :hidden="!identity">
    {{ identity && identity.text }}
    <details v-if="identity && identity.details" class="identity-details"><summary>{{ IDENTITY_DETAILS_LABEL }}</summary>{{ identity.details }}</details>
  </div>
</template>
