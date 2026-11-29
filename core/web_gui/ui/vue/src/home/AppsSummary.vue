<script setup lang="ts">
// "{All apps | N apps} · Change" under the power block: which apps the virtual network carries, and the way to the list.
import { computed, inject } from "vue";
import { APPS_SUMMARY_ALL, APPS_SUMMARY_COUNT, APPS_SUMMARY_LINK, APPS_SUMMARY_NONE } from "../common/pac-texts.ts";
import { STORE_KEY } from "../core/store.ts";
import { appsMode } from "./apps-mode.ts";

const store = inject(STORE_KEY)!;
const summary = computed(() => {
  const n = store.config?.tunnel?.apps?.length ?? 0;
  if (appsMode(store.config?.tunnel) === "all") return APPS_SUMMARY_ALL;
  return n === 0 ? APPS_SUMMARY_NONE : APPS_SUMMARY_COUNT(n);
});
</script>

<template>
  <p class="hint" id="tunnel-apps-summary">{{ summary }} · <a href="#apps">{{ APPS_SUMMARY_LINK }}</a></p>
</template>
