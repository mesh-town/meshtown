<script setup lang="ts">
// One grid of exit tiles: the "Any in …" tile of a country and one radio button per member. `v-model` is the shared choice of the card.
import { inTvPage } from "../browser/browser-setup.ts";
import { onTvTileKey } from "../tv-keys.ts";
import type { CountryGroup } from "./exit-countries.ts";
import { anyExitText, anyMetaText } from "./exit-country-texts.ts";
import { countryChoice, countryNameTag, exitMetaText, exitBusyMark, exitValue } from "./exit-list.ts";

const props = defineProps<{ group: CountryGroup; slotId: string; multi: boolean }>();
const anyValue = (code: string): string => exitValue(props.slotId, countryChoice(code), props.multi);
const choice = defineModel<string>({ required: true });
const emit = defineEmits<{ choose: [value: string] }>();
const tv = inTvPage();
const tileTab = tv ? 0 : undefined;
const radioTab = tv ? -1 : undefined;
</script>

<template>
  <div class="exit-tiles" :data-slot="slotId">
    <label v-if="group.any" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice-country" :data-country="group.any.code" :data-slot="slotId" :value="anyValue(group.any.code)" v-model="choice" @change="emit('choose', anyValue(group.any.code))"><span class="exit-label-text">{{ anyExitText(group.any.code) }}</span><span class="exit-meta" :data-country="group.any.code">{{ anyMetaText(group.any) }}</span></label>
    <label v-for="c in group.items" :key="c.idFull" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice" :data-id="c.idFull" :data-slot="slotId" :value="exitValue(slotId, c.idFull, multi)" :disabled="c.blocked" v-model="choice" @change="emit('choose', exitValue(slotId, c.idFull, multi))"><span class="exit-label-text" :data-id="c.idFull">{{ c.label }}{{ group.title ? "" : countryNameTag(c) }}</span><span class="exit-meta" :data-id="c.idFull">{{ exitMetaText(c) }}<span v-if="exitBusyMark(c)" class="exit-busy">{{ exitBusyMark(c) }}</span></span></label>
  </div>
</template>
