<script setup lang="ts">
// The "When Mesh Town is off" row of the setup wizard: what happens to sites while the node is not running. The answer is written at once.
import { computed, inject, ref, watch } from "vue";
import { STORE_KEY } from "../core/store.ts";
import { fieldErrorText, saveConfigFields } from "../core/save-config.ts";
import { appsMode } from "./apps-mode.ts";
import {
  HOME_WIZARD_STRICT_VPN_LATER, HOME_WIZARD_STRICT_VPN_OFF, HOME_WIZARD_STRICT_VPN_ON, HOME_WIZARD_STRICT_VPN_LEAD, HOME_WIZARD_STRICT_VPN_OFF_ALL, HOME_WIZARD_STRICT_VPN_OFF_CHOSEN,
  HOME_WIZARD_STRICT_VPN_ON_ALL, HOME_WIZARD_STRICT_VPN_ON_CHOSEN, HOME_WIZARD_STRICT_LEAD, HOME_WIZARD_STRICT_OFF, HOME_WIZARD_STRICT_OFF_HINT, HOME_WIZARD_STRICT_ON, HOME_WIZARD_STRICT_ON_HINT,
} from "./home-card-texts.ts";
import ChoiceGroup from "../common/ui/ChoiceGroup.vue";
import Stack from "../common/ui/Stack.vue";

const props = defineProps<{ vpn?: boolean }>();
const store = inject(STORE_KEY)!;
const fromState = computed(() => store.state?.socks?.strict === true);
// What the tiles show: the node's answer, except for the moment of a write.
const shown = ref(fromState.value);
const error = ref("");
// The "next time" note is about a change made now; it is not shown for an answer the user has not touched.
const changed = ref(false);
let inFlight = 0;
watch(fromState, (v) => { if (!inFlight) shown.value = v; });

const options = computed(() => [
  { id: "off", domId: "strict-off", label: props.vpn ? HOME_WIZARD_STRICT_VPN_OFF : HOME_WIZARD_STRICT_OFF },
  { id: "on", domId: "strict-on", label: props.vpn ? HOME_WIZARD_STRICT_VPN_ON : HOME_WIZARD_STRICT_ON },
]);
const chosenOnly = computed(() => appsMode(store.config?.tunnel) === "selected");
const vpnActive = computed(() => store.state?.tunnel?.enabled === true || store.state?.tunnel?.status === "starting");
const lead = computed(() => (props.vpn ? HOME_WIZARD_STRICT_VPN_LEAD : HOME_WIZARD_STRICT_LEAD));
const hint = computed(() => (props.vpn ? vpnHint() : shown.value ? HOME_WIZARD_STRICT_ON_HINT : HOME_WIZARD_STRICT_OFF_HINT));

function vpnHint(): string {
  const [on, off] = chosenOnly.value ? [HOME_WIZARD_STRICT_VPN_ON_CHOSEN, HOME_WIZARD_STRICT_VPN_OFF_CHOSEN] : [HOME_WIZARD_STRICT_VPN_ON_ALL, HOME_WIZARD_STRICT_VPN_OFF_ALL];
  const text = shown.value ? on : off;
  return vpnActive.value && changed.value ? text + " " + HOME_WIZARD_STRICT_VPN_LATER : text;
}

async function choose(id: string): Promise<void> {
  const strict = id === "on";
  const changes = { "socks.strict": strict };
  shown.value = strict;
  changed.value = true;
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
  <Stack gap="s" id="strict-choice" class="strict-choice">
    <p id="strict-lead" class="hint">{{ lead }}</p>
    <ChoiceGroup group-id="strict-seg" label-id="wizard-q-strict" :options="options" :picked="shown ? 'on' : 'off'" @pick="choose" />
    <p id="strict-hint" class="hint">{{ hint }}</p>
    <p v-if="error" id="strict-error" class="field-error-text" role="alert">{{ error }}</p>
  </Stack>
</template>
