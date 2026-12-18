<script setup lang="ts">
// The fields for sharing a device port (a serial or other local device).
import type { PortSource } from "./ports-devices.ts";
import Stack from "../common/ui/Stack.vue";
import {
  PORTS_DEVICE_HINT, PORTS_DEVICE_LABEL, PORTS_DEVICE_PLACEHOLDER, PORTS_SOURCE_DEVICE, PORTS_SOURCE_LABEL, PORTS_SOURCE_THIS,
} from "./ports-texts.ts";

// "This computer / Another device" choice; the second one has the address of the device. `idPrefix` sets the field ids.
defineProps<{ idPrefix: string }>();
const source = defineModel<PortSource>("source", { required: true });
const address = defineModel<string>("address", { required: true });
</script>

<template>
  <Stack gap="s">
    <div class="row-inline">
      <select :id="idPrefix + 'source'" v-model="source" class="input port-add-proto" :aria-label="PORTS_SOURCE_LABEL">
        <option value="this">{{ PORTS_SOURCE_THIS }}</option>
        <option value="device">{{ PORTS_SOURCE_DEVICE }}</option>
      </select>
      <input v-if="source === 'device'" :id="idPrefix + 'device'" v-model="address" type="text" class="input" maxlength="21" autocomplete="off" :placeholder="PORTS_DEVICE_PLACEHOLDER" :aria-label="PORTS_DEVICE_LABEL">
    </div>
    <p v-if="source === 'device'" class="hint">{{ PORTS_DEVICE_HINT }}</p>
  </Stack>
</template>
