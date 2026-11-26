<script setup lang="ts">
// The tunnel switch on the node page: the state under it, the notice about the administrator password,
// the banner with "Repair" after a crash. The node without a `tunnel` block gets nothing; where the VPN is not available only the banner can show.
import { computed, inject, ref } from "vue";
import {
  APPS_SUMMARY_ALL, APPS_SUMMARY_COUNT, APPS_SUMMARY_NONE, APPS_SUMMARY_LINK, TUNNEL_BANNER_REPAIR, TUNNEL_REPAIR, TUNNEL_SWITCH_LABEL, TUNNEL_SWITCH_NOTE,
} from "../common/pac-texts.ts";
import { STORE_KEY } from "../core/store.ts";
import { appsMode } from "./apps-mode.ts";
import { repairTunnel, setTunnel } from "./tunnel-actions.ts";
import { tunnelView } from "./tunnel-toggle.ts";

const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state, appsMode(store.config?.tunnel)));
// The switch only where the VPN can be turned on; the repair banner shows wherever leftovers of a crashed helper exist.
const available = computed(() => store.config?.tunnel?.available === true);
const summary = computed(() => {
  const n = store.config?.tunnel?.apps?.length ?? 0;
  if (appsMode(store.config?.tunnel) === "all") return APPS_SUMMARY_ALL;
  return n === 0 ? APPS_SUMMARY_NONE : APPS_SUMMARY_COUNT(n);
});
const error = ref("");
const busy = ref(false);

async function run(task: () => Promise<string>): Promise<void> {
  busy.value = true;
  error.value = await task();
  busy.value = false;
}
const onToggle = (e: Event): Promise<void> => run(() => setTunnel(store, (e.target as HTMLInputElement).checked));
</script>

<template>
  <div v-if="view" id="tunnel-toggle" class="tunnel-toggle">
    <div v-if="view.repair" id="tunnel-repair-banner" class="banner" role="alert">
      <span>{{ TUNNEL_BANNER_REPAIR }}</span>
      <button type="button" class="btn btn-sm" id="tunnel-repair" :disabled="busy" @click="run(() => repairTunnel())">{{ TUNNEL_REPAIR }}</button>
    </div>
    <template v-if="available">
    <label class="exit-row">
      <input type="checkbox" id="tunnel-switch" role="switch" :checked="view.checked" :disabled="view.disabled || busy" @change="onToggle">
      <span class="exit-label-text">{{ TUNNEL_SWITCH_LABEL }}</span>
    </label>
    <p class="hint" id="tunnel-state" :class="{ 'field-error-text': view.failed }">{{ view.label }}</p>
    <p v-if="store.state?.tunnel?.status !== 'on'" class="hint" id="tunnel-note">{{ TUNNEL_SWITCH_NOTE }}</p>
    <p class="hint" id="tunnel-apps-summary">{{ summary }} <a href="#apps">{{ APPS_SUMMARY_LINK }}</a></p>
    </template>
    <p v-if="error" id="tunnel-error" class="field-error-text" role="alert">{{ error }}</p>
  </div>
</template>
