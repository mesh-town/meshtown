<script setup lang="ts">
// The component gallery (`#ui-gallery`): every primitive of the kit in all its states, for the eye and for the layout checks.
import { ref } from "vue";
import ButtonRow from "./ButtonRow.vue";
import Card from "./Card.vue";
import ChoiceGroup from "./ChoiceGroup.vue";
import Field from "./Field.vue";
import Stack from "./Stack.vue";
import StepStrip from "./StepStrip.vue";
import type { StripStep } from "../../home/wizard/wizard-steps.ts";

const tiles = [
  { id: "a", domId: "gal-tile-a", label: "Browser only", note: "Only the browser goes through the network." },
  { id: "b", domId: "gal-tile-b", label: "System proxy", note: "Every app that honours the system proxy settings." },
  { id: "c", domId: "gal-tile-c", label: "Whole device", note: "All traffic of this device." },
];
const grid = ["macOS", "Windows", "Linux", "iOS", "Android"].map((n) => ({ id: n, domId: `gal-os-${n}`, label: n }));
const pair = [{ id: "on", domId: "gal-pair-on", label: "On" }, { id: "off", domId: "gal-pair-off", label: "Off" }];
const strip: StripStep[] = [{ id: "join", state: "done" }, { id: "scope", state: "current" }, { id: "exit", state: "open" }, { id: "connect", state: "locked" }];
const picked = ref<Record<string, string | null>>({ tiles: "a", grid: "Linux", pair: "off" });
const pick = (group: string, id: string): void => { picked.value[group] = id; };
</script>

<template>
  <div id="ui-gallery">
    <Card title="Choice groups">
      <Stack gap="l">
        <ChoiceGroup group-id="gal-tiles" label="Tiles" :options="tiles" :picked="picked.tiles" @pick="(x) => pick('tiles', x)" />
        <ChoiceGroup group-id="gal-grid" label="Grid" layout="grid" :options="grid" :picked="picked.grid" @pick="(x) => pick('grid', x)" />
        <ChoiceGroup group-id="gal-pair" label="Pair" :options="pair" :picked="picked.pair" @pick="(x) => pick('pair', x)" />
      </Stack>
    </Card>
    <Card title="Button row">
      <ButtonRow>
        <button type="button" class="btn">First</button>
        <button type="button" class="btn">Second</button>
        <button type="button" class="btn">Third action</button>
      </ButtonRow>
    </Card>
    <Card title="Stack">
      <Stack gap="m">
        <p class="hint">One</p>
        <p class="hint">Two</p>
        <p class="hint">Three</p>
      </Stack>
    </Card>
    <Card title="Step strip">
      <StepStrip id="gal-strip-list" id-prefix="gal-strip" :steps="strip" :has-net="false" />
    </Card>
    <Card title="Field">
      <Field label="Name" for-id="gal-name" hint="Shown to the other devices." error="This name is taken.">
        <input id="gal-name" class="input" value="laptop">
      </Field>
    </Card>
  </div>
</template>
