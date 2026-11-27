<script setup lang="ts">
// Under the "VPN" answer of the wizard: the app list, the button, the state, and the way back to the proxy settings on a failure.
import { computed, inject, ref } from "vue";
import {
  APPS_NEED_ONE_OR_ALL, MODE_TUNNEL_NOTE, MODE_TUNNEL_NOTE_RUNNING, TUNNEL_PANEL_DONE, TUNNEL_PANEL_OFF, TUNNEL_STATE_OFF, TUNNEL_TRY_AGAIN, TUNNEL_TURN_ON, TUNNEL_USE_PROXY,
} from "../../common/pac-texts.ts";
import { STORE_KEY } from "../../core/store.ts";
import ButtonRow from "../../common/ui/ButtonRow.vue";
import Stack from "../../common/ui/Stack.vue";
import { setTunnel } from "../tunnel-actions.ts";
import { tunnelView } from "../tunnel-toggle.ts";
import StrictChoice from "../StrictChoice.vue";
import AppList from "./AppList.vue";

defineEmits<{ proxy: [] }>();
const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state, store.config?.tunnel?.apps));
const error = ref("");
const busy = ref(false);
const appsReady = ref(true);
const on = computed(() => view.value?.checked === true);
const stateText = computed(() => (view.value?.label === TUNNEL_STATE_OFF ? TUNNEL_PANEL_OFF : view.value?.label));

async function turnOn(): Promise<void> {
  busy.value = true;
  error.value = await setTunnel(store, true);
  busy.value = false;
}
</script>

<template>
  <Stack v-if="view" gap="m" id="tunnel-panel">
    <p class="hint">{{ store.state?.tunnel?.status === "on" ? MODE_TUNNEL_NOTE_RUNNING : MODE_TUNNEL_NOTE }}</p>
    <AppList id-prefix="wz-" :need-text="APPS_NEED_ONE_OR_ALL" @ready="(v: boolean) => (appsReady = v)" />
    <StrictChoice vpn />
    <ButtonRow v-if="!on"><button type="button" class="btn btn-primary" id="tunnel-turn-on" :disabled="view.disabled || busy || !appsReady" :aria-describedby="appsReady ? undefined : 'wz-app-need-one'" @click="turnOn">{{ view.failed ? TUNNEL_TRY_AGAIN : TUNNEL_TURN_ON }}</button></ButtonRow>
    <p class="hint" id="tunnel-state" :class="{ 'field-error-text': view.failed }">{{ stateText }}</p>
    <p v-if="on" class="hint" id="tunnel-done">{{ TUNNEL_PANEL_DONE }}</p>
    <p v-if="error" id="tunnel-error" class="field-error-text" role="alert">{{ error }}</p>
    <ButtonRow v-if="view.failed || error"><button type="button" class="link-more" id="tunnel-use-proxy" @click="$emit('proxy')">{{ TUNNEL_USE_PROXY }}</button></ButtonRow>
  </Stack>
</template>
