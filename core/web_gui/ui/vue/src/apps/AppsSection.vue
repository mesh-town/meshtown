<script setup lang="ts">
// The "Apps" tab: which apps go through the network when the VPN is on. The same choice as in the setup wizard.
import { computed, inject } from "vue";
import { APPS_LIVE_NOTE, APPS_NEED_ONE_OR_ALL, VPN_POWER_NO_TOWN } from "../common/pac-texts.ts";
import { STORE_KEY } from "../core/store.ts";
import AppList from "../home/wizard/AppList.vue";
import Card from "../common/ui/Card.vue";
import VpnPower from "../common/ui/VpnPower.vue";
import Stack from "../common/ui/Stack.vue";
import { APPS_TAB_LEAD } from "./apps-texts.ts";

const store = inject(STORE_KEY)!;
const live = computed(() => store.state?.tunnel?.enabled === true);
</script>

<template>
  <Card id="apps-section">
   <Stack gap="m">
    <p class="hint" id="apps-lead">{{ APPS_TAB_LEAD }}</p>
    <VpnPower context="apps" :blocked="store.state?.network ? undefined : VPN_POWER_NO_TOWN" />
    <AppList :need-text="APPS_NEED_ONE_OR_ALL" />
    <p v-if="live" class="hint" id="apps-live-note">{{ APPS_LIVE_NOTE }}</p>
   </Stack>
  </Card>
</template>
