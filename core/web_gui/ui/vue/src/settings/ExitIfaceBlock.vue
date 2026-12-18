<script setup lang="ts">
// "Connection for exit traffic" and "Internal network for exit users" in Settings → Advanced: two fields for each
// shown town that lets members open sites through this computer. With two or more towns, the town name stands above its field. Not in the phone app.
import { computed, inject } from "vue";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { netConfig, netName, peersSlots } from "../core/slots.ts";
import { STORE_KEY } from "../core/store.ts";
import type { ConfigDocument } from "../core/api-types.ts";
import Stack from "../common/ui/Stack.vue";
import ExitIfaceField from "../peers/ExitIfaceField.vue";
import ExitInternalField from "../peers/ExitInternalField.vue";
import { getPath } from "./settings-fields.ts";

const store = inject(STORE_KEY);
if (!store) throw new Error("ExitIfaceBlock: store not provided (STORE_KEY)");

const inApp = inAppPage();
const slots = computed(() => peersSlots(store.nets, store.slots));
const withExit = computed(() => slots.value.filter((id) => !!getPath(netConfig(store, id) as ConfigDocument | null, "exit.enabled")));
</script>

<template>
  <Stack v-if="!inApp && withExit.length" gap="s" id="settings-exit-iface">
    <Stack v-for="id in withExit" :key="id" gap="s">
      <h3 v-if="slots.length > 1" class="ui-subtitle">{{ netName(store.nets, id) }}</h3>
      <ExitIfaceField :slot="id" :id-suffix="slots.length > 1 ? `-${id}` : ''" />
      <ExitInternalField :slot="id" :id-suffix="slots.length > 1 ? `-${id}` : ''" />
    </Stack>
  </Stack>
</template>
