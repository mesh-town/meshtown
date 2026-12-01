<script setup lang="ts">
// Under the "VPN" answer of the wizard: the app list and the strict choice. The turn-on block is the next row.
import { computed, inject } from "vue";
import { STORE_KEY } from "../../core/store.ts";
import Stack from "../../common/ui/Stack.vue";
import { tunnelView } from "../tunnel-toggle.ts";
import StrictChoice from "../StrictChoice.vue";
import AppList from "./AppList.vue";
import { appsMode } from "../apps-mode.ts";

const emit = defineEmits<{ ready: [boolean] }>();
const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state, appsMode(store.config?.tunnel)));
</script>

<template>
  <Stack v-if="view" gap="m" id="tunnel-panel">
    <AppList id-prefix="wz-" need-text="" hide-question labelledby="wizard-q-mode" @ready="(v: boolean) => emit('ready', v)" />
    <StrictChoice vpn />
  </Stack>
</template>
