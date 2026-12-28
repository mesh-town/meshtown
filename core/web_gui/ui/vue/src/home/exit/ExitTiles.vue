<script setup lang="ts">
// The exit tiles of one town, grouped by country when a country has a choice. `v-model` is the shared choice of the card.
import { computed } from "vue";
import ExitTileGroup from "./ExitTileGroup.vue";
import { countryGroups } from "./exit-countries.ts";
import type { ExitCandidate } from "./exit-list.ts";

const props = defineProps<{ items: ExitCandidate[]; slotId: string; multi: boolean; country: string | null }>();
const groups = computed(() => countryGroups(props.items, props.country));
const titled = computed(() => groups.value.some((g) => g.title !== null));
const choice = defineModel<string>({ required: true });
const emit = defineEmits<{ choose: [value: string] }>();
</script>

<template>
  <div v-if="titled" class="exit-countries">
    <div v-for="g in groups" :key="g.code ?? ''" class="exit-country">
      <h5 class="exit-country-title">{{ g.title }}</h5>
      <ExitTileGroup v-model="choice" :group="g" :slot-id="slotId" :multi="multi" @choose="emit('choose', $event)" />
    </div>
  </div>
  <ExitTileGroup v-else v-model="choice" :group="groups[0]!" :slot-id="slotId" :multi="multi" @choose="emit('choose', $event)" />
</template>
