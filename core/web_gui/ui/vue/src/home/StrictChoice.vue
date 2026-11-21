<script setup lang="ts">
// The "When Mesh Town is off" row of the setup wizard: what happens to sites while the node is not running. The answer is written at once.
import { computed, inject, ref, watch } from "vue";
import { STORE_KEY } from "../core/store.ts";
import { fieldErrorText, saveConfigFields } from "../core/save-config.ts";
import {
  HOME_WIZARD_STRICT_LEAD, HOME_WIZARD_STRICT_OFF, HOME_WIZARD_STRICT_OFF_HINT, HOME_WIZARD_STRICT_ON, HOME_WIZARD_STRICT_ON_HINT,
} from "./home-card-texts.ts";
import StepChoice from "./wizard/StepChoice.vue";

const store = inject(STORE_KEY)!;
const fromState = computed(() => store.state?.socks?.strict === true);
// What the tiles show: the node's answer, except for the moment of a write.
const shown = ref(fromState.value);
const error = ref("");
let inFlight = 0;
watch(fromState, (v) => { if (!inFlight) shown.value = v; });

const options = [
  { id: "off", domId: "strict-off", label: HOME_WIZARD_STRICT_OFF },
  { id: "on", domId: "strict-on", label: HOME_WIZARD_STRICT_ON },
];
const hint = computed(() => (shown.value ? HOME_WIZARD_STRICT_ON_HINT : HOME_WIZARD_STRICT_OFF_HINT));

async function choose(id: string): Promise<void> {
  const strict = id === "on";
  const changes = { "socks.strict": strict };
  shown.value = strict;
  error.value = "";
  inFlight++;
  const res = await saveConfigFields(store, changes);
  inFlight--;
  if (res.ok) return;
  error.value = fieldErrorText(res.error, changes);
  shown.value = fromState.value;
}
</script>

<template>
  <div id="strict-choice" class="strict-choice">
    <p id="strict-lead" class="hint">{{ HOME_WIZARD_STRICT_LEAD }}</p>
    <StepChoice group-id="strict-seg" label-id="wizard-q-strict" :options="options" :picked="shown ? 'on' : 'off'" @pick="choose" />
    <p id="strict-hint" class="hint">{{ hint }}</p>
    <p v-if="error" id="strict-error" class="field-error-text" role="alert">{{ error }}</p>
  </div>
</template>
