<script setup lang="ts">
// The exit tiles of one town: one radio button per member. `v-model` is the shared choice of the card.
import { inTvPage } from "../browser/browser-setup.ts";
import { onTvTileKey } from "../tv-keys.ts";
import { countryNameTag, exitMetaText, exitBusyMark, exitValue } from "./exit-list.ts";
import type { ExitCandidate } from "./exit-list.ts";

defineProps<{ items: ExitCandidate[]; slotId: string; multi: boolean }>();
const choice = defineModel<string>({ required: true });
const emit = defineEmits<{ choose: [value: string] }>();
const tv = inTvPage();
const tileTab = tv ? 0 : undefined;
const radioTab = tv ? -1 : undefined;
</script>

<template>
  <div class="exit-tiles" :data-slot="slotId">
    <label v-for="c in items" :key="c.idFull" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice" :data-id="c.idFull" :data-slot="slotId" :value="exitValue(slotId, c.idFull, multi)" :disabled="c.blocked" v-model="choice" @change="emit('choose', exitValue(slotId, c.idFull, multi))"><span class="exit-label-text" :data-id="c.idFull">{{ c.label }}{{ countryNameTag(c) }}</span><span class="exit-meta" :data-id="c.idFull">{{ exitMetaText(c) }}<span v-if="exitBusyMark(c)" class="exit-busy">{{ exitBusyMark(c) }}</span></span></label>
  </div>
</template>
