<script setup lang="ts">
// The "browser connected" line of the browser card: the result and one button (connect, or show and hide the setup).
import { BROWSER_CONNECT, BROWSER_CONNECTED, BROWSER_NOT_CONNECTED, BROWSER_SETUP_HIDE, BROWSER_SETUP_SHOW } from "./browser-probe-texts.ts";

defineProps<{ connected: boolean; open: boolean }>();
defineEmits<{ connect: []; toggle: [] }>();
</script>

<template>
  <p id="browser-status" class="browser-status" role="status">
    <span>{{ connected ? BROWSER_CONNECTED : BROWSER_NOT_CONNECTED }}</span>
    {{ " " }}
    <button v-if="connected" type="button" class="link-more" id="browser-setup-toggle" :aria-expanded="open" @click="$emit('toggle')">{{ open ? BROWSER_SETUP_HIDE : BROWSER_SETUP_SHOW }}</button>
    <button v-else type="button" class="btn btn-sm" id="browser-connect" @click="$emit('connect')">{{ BROWSER_CONNECT }}</button>
  </p>
</template>
