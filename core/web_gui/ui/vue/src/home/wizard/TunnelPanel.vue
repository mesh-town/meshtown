<script setup lang="ts">
// Under the "VPN" answer of the wizard: the app list, the strict choice, and the power block with the turn-on button.
import { computed, inject, ref } from "vue";
import { APPS_NEED_ONE_OR_ALL, MODE_TUNNEL_NOTE, MODE_TUNNEL_NOTE_RUNNING } from "../../common/pac-texts.ts";
import { STORE_KEY } from "../../core/store.ts";
import Stack from "../../common/ui/Stack.vue";
import VpnPower from "../../common/ui/VpnPower.vue";
import { tunnelView } from "../tunnel-toggle.ts";
import StrictChoice from "../StrictChoice.vue";
import AppList from "./AppList.vue";

defineEmits<{ proxy: []; exit: [] }>();
const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state, store.config?.tunnel?.apps));
const appsReady = ref(true);
</script>

<template>
  <Stack v-if="view" gap="m" id="tunnel-panel">
    <p class="hint">{{ store.state?.tunnel?.status === "on" ? MODE_TUNNEL_NOTE_RUNNING : MODE_TUNNEL_NOTE }}</p>
    <AppList id-prefix="wz-" need-text="" @ready="(v: boolean) => (appsReady = v)" />
    <StrictChoice vpn />
    <VpnPower context="wizard" :blocked="appsReady ? undefined : APPS_NEED_ONE_OR_ALL" @proxy="$emit('proxy')" @exit="$emit('exit')" />
  </Stack>
</template>
