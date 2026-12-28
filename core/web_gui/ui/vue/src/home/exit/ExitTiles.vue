<script setup lang="ts">
// The exit tiles of one town, grouped by country: one radio button per member and one per country. `v-model` is the shared choice of the card.
import { inTvPage } from "../browser/browser-setup.ts";
import { onTvTileKey } from "../tv-keys.ts";
import { computed } from "vue";
import { countryGroups } from "./exit-countries.ts";
import { anyExitText, anyMetaText } from "./exit-country-texts.ts";
import { countryChoice, exitMetaText, exitBusyMark, exitValue } from "./exit-list.ts";
import type { ExitCandidate } from "./exit-list.ts";

const props = defineProps<{ items: ExitCandidate[]; slotId: string; multi: boolean; country: string | null }>();
const groups = computed(() => countryGroups(props.items, props.country));
const anyValue = (code: string): string => exitValue(props.slotId, countryChoice(code), props.multi);
const choice = defineModel<string>({ required: true });
const emit = defineEmits<{ choose: [value: string] }>();
const tv = inTvPage();
const tileTab = tv ? 0 : undefined;
const radioTab = tv ? -1 : undefined;
</script>

<template>
  <template v-for="g in groups" :key="g.code ?? ''">
    <h5 v-if="g.title" class="exit-country-title">{{ g.title }}</h5>
    <div class="exit-tiles" :data-slot="slotId">
      <label v-if="g.any" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice-country" :data-country="g.any.code" :data-slot="slotId" :value="anyValue(g.any.code)" v-model="choice" @change="emit('choose', anyValue(g.any.code))"><span class="exit-label-text">{{ anyExitText(g.any.code) }}</span><span class="exit-meta" :data-country="g.any.code">{{ anyMetaText(g.any) }}</span></label>
      <label v-for="c in g.items" :key="c.idFull" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice" :data-id="c.idFull" :data-slot="slotId" :value="exitValue(slotId, c.idFull, multi)" :disabled="c.blocked" v-model="choice" @change="emit('choose', exitValue(slotId, c.idFull, multi))"><span class="exit-label-text" :data-id="c.idFull">{{ c.label }}</span><span class="exit-meta" :data-id="c.idFull">{{ exitMetaText(c) }}<span v-if="exitBusyMark(c)" class="exit-busy">{{ exitBusyMark(c) }}</span></span></label>
    </div>
  </template>
</template>
