<script setup lang="ts">
// The "Apps" tab: which apps go through the network when the VPN is on. The same choice as in the setup wizard.
import { computed, inject } from "vue";
import { APPS_LIVE_NOTE, APPS_NEED_ONE_OR_ALL } from "../common/pac-texts.ts";
import { STORE_KEY } from "../core/store.ts";
import AppList from "../home/wizard/AppList.vue";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";
import { APPS_TAB_LEAD, APPS_TAB_TURN_ON, APPS_TAB_VPN_OFF } from "./apps-texts.ts";

const store = inject(STORE_KEY)!;
const live = computed(() => store.state?.tunnel?.enabled === true);
</script>

<template>
  <Card id="apps-section">
   <Stack gap="m">
    <p class="hint" id="apps-lead">{{ APPS_TAB_LEAD }}</p>
    <p v-if="!live" class="hint" id="apps-off-note">{{ APPS_TAB_VPN_OFF }} <a href="#home" id="apps-turn-on">{{ APPS_TAB_TURN_ON }}</a></p>
    <AppList :need-text="APPS_NEED_ONE_OR_ALL" :disabled="!live" />
    <p v-if="live" class="hint" id="apps-live-note">{{ APPS_LIVE_NOTE }}</p>
   </Stack>
  </Card>
</template>
