<script setup lang="ts">
// Under the "Tunnel" answer of the wizard: the button, the state, and the way back to the proxy settings on a failure.
import { computed, inject, ref } from "vue";
import { MODE_TUNNEL_NOTE, TUNNEL_TRY_AGAIN, TUNNEL_TURN_ON, TUNNEL_USE_PROXY } from "../../common/pac-texts.ts";
import { STORE_KEY } from "../../core/store.ts";
import { setTunnel } from "../tunnel-actions.ts";
import { tunnelView } from "../tunnel-toggle.ts";

defineEmits<{ proxy: [] }>();
const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state));
const error = ref("");
const busy = ref(false);
const on = computed(() => view.value?.checked === true);

async function turnOn(): Promise<void> {
  busy.value = true;
  error.value = await setTunnel(store, true);
  busy.value = false;
}
</script>

<template>
  <div v-if="view" id="tunnel-panel">
    <p class="hint">{{ MODE_TUNNEL_NOTE }}</p>
    <button v-if="!on" type="button" class="btn" id="tunnel-turn-on" :disabled="view.disabled || busy" @click="turnOn">{{ view.failed ? TUNNEL_TRY_AGAIN : TUNNEL_TURN_ON }}</button>
    <p class="hint" id="tunnel-state" :class="{ 'field-error-text': view.failed }">{{ view.label }}</p>
    <p v-if="error" id="tunnel-error" class="field-error-text" role="alert">{{ error }}</p>
    <button v-if="view.failed || error" type="button" class="link-more" id="tunnel-use-proxy" @click="$emit('proxy')">{{ TUNNEL_USE_PROXY }}</button>
  </div>
</template>
