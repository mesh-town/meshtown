<script setup lang="ts">
// The questions page of the setup wizard: the rows down to the cursor, one under another; a row opens the next one when answered.
import { computed } from "vue";
import { HOME_PROXY_OFF, HOME_PROXY_OFF_LINK } from "../home-card-texts.ts";
import { PAC_OS_LIST } from "../pac-setup.ts";
import StepChoice from "./StepChoice.vue";
import StrictChoice from "../StrictChoice.vue";
import StepGuide from "./StepGuide.vue";
import TunnelPanel from "./TunnelPanel.vue";
import WhatDetails from "./WhatDetails.vue";
import { browserTiles } from "./guide-content.ts";
import type { WizardView } from "./use-wizard.ts";
import { WHAT_BROWSER, WHAT_BROWSER_NOTE, WHAT_PROXY, WHAT_PROXY_NOTE, WHAT_TUNNEL, WHAT_TUNNEL_NOTE } from "./mode-texts.ts";
import { WIZ_Q_DEVICE, WIZ_QUESTIONS } from "./wizard-texts.ts";

const props = defineProps<{ w: WizardView }>();
const whatOptions = computed(() => [
  { id: "browser", domId: "scope-browser", label: WHAT_BROWSER, note: WHAT_BROWSER_NOTE },
  { id: "proxy", domId: "scope-system", label: WHAT_PROXY, note: WHAT_PROXY_NOTE },
  ...(props.w.ctx.value.tunnel ? [{ id: "tunnel", domId: "scope-tunnel", label: WHAT_TUNNEL, note: WHAT_TUNNEL_NOTE }] : []),
]);
const osOptions = PAC_OS_LIST.map(([id, label]) => ({ id, domId: `os-${id}`, label }));
const browserOptions = computed(() => browserTiles(props.w.os.value).map(([id, label]) => ({ id, domId: `browser-${id}`, label })));
function title(id: string): string {
  if (id === "guide") return props.w.guide.value.title;
  if (id === "os" && props.w.router.value) return WIZ_Q_DEVICE;
  return WIZ_QUESTIONS[id as "scope" | "os" | "mode" | "browser" | "strict"];
}
// A row above the cursor already has its answer: its heading is quieter.
const answeredRow = (id: string): boolean => id !== props.w.step.value;
</script>

<template>
  <section v-for="id in w.rows.value" :key="id" :class="['wizard-row', { answered: answeredRow(id) }]" :data-step="id">
    <h3 :id="`wizard-q-${id}`" tabindex="-1">{{ title(id) }}</h3>
    <template v-if="id === 'scope'">
      <p v-if="!w.ctx.value.proxyOn" id="proxy-hint">{{ HOME_PROXY_OFF }} <a href="#settings">{{ HOME_PROXY_OFF_LINK }}</a></p>
      <template v-else>
        <StepChoice group-id="scope-seg" label-id="wizard-q-scope" :options="whatOptions" :picked="w.what.value" @pick="(x) => w.pickWhat(x as 'browser' | 'proxy' | 'tunnel')" />
        <WhatDetails :what="w.what.value" />
      </template>
    </template>
    <StepChoice v-else-if="id === 'os'" group-id="os-seg" label-id="wizard-q-os" :options="osOptions" :picked="w.os.value" @pick="(o) => w.pickOs(o as typeof w.os.value)" />
    <TunnelPanel v-else-if="id === 'mode'" @proxy="w.pickWhat('proxy')" />
    <StepChoice v-else-if="id === 'browser'" group-id="browser-seg" label-id="wizard-q-browser" :options="browserOptions" :picked="w.browser.value" @pick="(b) => w.pickBrowser(b as typeof w.browser.value)" />
    <StrictChoice v-else-if="id === 'strict'" />
    <StepGuide v-else :guide="w.guide.value" @to-system="w.toSystem" />
  </section>
</template>
