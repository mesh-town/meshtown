<script setup lang="ts">
// "Connect the browser": the PAC address with copying, the system and steps, the manual block (SOCKS5) under a disclosure.
import { computed, inject, ref } from "vue";
import { detectBrowser, type StepValue } from "./browser-setup.ts";
import {
  BROWSER_FIREFOX, BROWSER_LABEL, BROWSER_OTHER, FIREFOX_STEPS, OTHER_BROWSER_EASIEST, OTHER_BROWSER_EXTENSION,
  OTHER_BROWSER_NO_PROXY, OTHER_BROWSER_SAFARI, OS_LABEL, PAC_ADDR_LABEL, PAC_NO_EXIT_NOTE, PAC_TITLE, PAC_WHY, WIZARD_AGAIN,
} from "../../common/pac-texts.ts";
import { STORE_KEY } from "../../core/store.ts";
import { isRouter } from "../../lan/nets-view.ts";
import ChoiceGroup from "../../common/ui/ChoiceGroup.vue";
import ManualSetup from "../ManualSetup.vue";
import { PAC_OS_LIST, copyAriaLabel } from "./pac-setup.ts";
import {
  HOME_CARD_TITLE_VPN, HOME_COPIED, HOME_COPY_ADDR, HOME_COPY_PORT, HOME_COPY_SHORT, HOME_LAN_LEAD_HOME, HOME_LAN_LEAD_MULTI,
  HOME_LAN_LEAD_SINGLE, HOME_LAN_TYPE, HOME_OS_GROUP_LABEL, HOME_PROXY_OFF, HOME_PROXY_OFF_LINK,
} from "../home-card-texts.ts";
import { useHomeContext } from "../use-home.ts";
import VpnPower from "../../common/ui/VpnPower.vue";
import { panelCoversVpn } from "../home-view.ts";
import { TUNNEL_BANNER_REPAIR, TUNNEL_REPAIR, VPN_POWER_NO_TOWN } from "../../common/pac-texts.ts";
import { tunnelView } from "../tunnel-toggle.ts";
import { repairTunnel } from "../tunnel-actions.ts";
import AppsSummary from "../AppsSummary.vue";
import BrowserStatus from "./BrowserStatus.vue";
import { useBrowserProbe } from "./use-browser-probe.ts";
import TermText from "../wizard/TermText.vue";
import { WHAT_PROXY } from "../wizard/mode-texts.ts";
import { tunnelOffered } from "../wizard/what-options.ts";
import { pickWhat, whatShown } from "../pick-what.ts";
import WhatTiles from "../WhatTiles.vue";
import Card from "../../common/ui/Card.vue";
import Stack from "../../common/ui/Stack.vue";

const COPY: Record<StepValue, [string, string]> = { pac: ["pac-copy-btn", HOME_COPY_ADDR], host: ["socks-copy-btn", HOME_COPY_ADDR], port: ["socks-copy-port-btn", HOME_COPY_PORT], lan: ["socks-copy-lan-btn", HOME_COPY_SHORT] };
const OS_IDS: Record<string, string> = { mac: "os-mac", windows: "os-windows", linux: "os-linux", android: "os-android", ios: "os-ios" };
const store = inject(STORE_KEY)!;
const { form, proxy, ...h } = useHomeContext(store);
const router = computed(() => isRouter(store.state ?? {}));
const scope = computed(() => form.browser.scope);
const offered = computed(() => tunnelOffered(store));
const what = computed(() => whatShown(form.browser, offered.value, store.state?.tunnel?.status === "on"));
const viaTunnel = computed(() => what.value === "tunnel");
// The power block where the VPN tile is chosen, or where the proxy is off and the VPN is the only thing left to switch.
const showVpn = computed(() => offered.value && (viaTunnel.value || !proxy.value.on));
const { shown: probe } = useBrowserProbe(store);
const setupOpen = ref(false);
// A connected browser folds the card into one line; the repair banner stays.
const folded = computed(() => probe.value === "connected" && !setupOpen.value);
const repair = computed(() => tunnelView(store.state)?.repair === true);
const repairing = ref(false);
const repairError = ref("");
async function runRepair(): Promise<void> {
  repairing.value = true;
  repairError.value = await repairTunnel();
  repairing.value = false;
}
const BROWSERS: ["firefox" | "other", string][] = [["firefox", BROWSER_FIREFOX], ["other", BROWSER_OTHER]];
const osChoices = PAC_OS_LIST.map(([id, label]) => ({ id, domId: OS_IDS[id], label, data: { "data-os": id } }));
const browserChoices = BROWSERS.map(([id, label]) => ({ id, domId: "browser-" + id, label }));
const detected = typeof navigator === "undefined" ? "firefox" : detectBrowser(navigator.userAgent || "");
// Saved answer first (firefox stays firefox, anything else is "other"), then the browser the page runs in.
const browserKind = computed(() => ((form.browser.pick ?? detected) === "firefox" ? "firefox" : "other"));
const LAN_LEAD = { single: HOME_LAN_LEAD_SINGLE, home: HOME_LAN_LEAD_HOME, multi: HOME_LAN_LEAD_MULTI };
</script>

<template>
  <Card class="home-proxy-card" id="home-proxy" title-id="home-proxy-title" :title="offered ? HOME_CARD_TITLE_VPN : PAC_TITLE">
    <Stack gap="m">
    <BrowserStatus v-if="probe !== 'unknown'" :connected="probe === 'connected'" :open="setupOpen" @connect="h.setMark('browser')" @toggle="setupOpen = !setupOpen" />
    <p v-if="!proxy.on" id="proxy-hint">{{ HOME_PROXY_OFF }} <a href="#settings">{{ HOME_PROXY_OFF_LINK }}</a></p>
    <div v-if="repair" id="tunnel-repair-banner" class="banner" role="alert">
      <span>{{ TUNNEL_BANNER_REPAIR }}</span>
      <button type="button" class="btn btn-sm" id="tunnel-repair" :disabled="repairing" @click="runRepair">{{ TUNNEL_REPAIR }}</button>
    </div>
    <p v-if="repairError" id="tunnel-error" class="field-error-text" role="alert">{{ repairError }}</p>
    <template v-if="!folded">
    <WhatTiles v-if="proxy.on" :offered="offered" :running="store.state?.tunnel?.status === 'on'" :picked="what" @pick="(id) => pickWhat(form, h.pickScope, id)" />
    <template v-if="showVpn">
      <VpnPower context="home" :quiet="panelCoversVpn(h.panel.value)" :blocked="store.state?.network ? undefined : VPN_POWER_NO_TOWN" @exit="h.pickOther" />
      <AppsSummary />
    </template>
    <template v-if="proxy.on && what && !viaTunnel">
      <p id="proxy-hint">{{ proxy.intro }}</p>
      <p class="pac-row" id="pac-row"><span><TermText :text="PAC_ADDR_LABEL" /></span> <code class="mono pac-url" id="pac-url-text">{{ proxy.pacUrl }}</code> <button type="button" class="btn btn-sm" :id="COPY.pac[0]" :aria-label="copyAriaLabel('pac', form.browser.copied)" @click="h.copy('pac')">{{ form.browser.copied === "pac" ? HOME_COPIED : COPY.pac[1] }}</button></p>
      <p class="hint" id="pac-copy-note" :hidden="form.browser.noteKind !== 'pac' || !form.browser.note">{{ form.browser.note }}</p>
      <p class="hint" id="pac-why">{{ PAC_WHY }}</p>
      <p v-if="!form.exitChoice && !router" class="hint" id="pac-no-exit">{{ PAC_NO_EXIT_NOTE }}</p>
      <p v-if="proxy.lanView">
        <span id="proxy-lan">{{ LAN_LEAD[proxy.lanView.kind] }} <template v-for="(a, i) in proxy.lanView.items" :key="a.addr"><template v-if="i"> · </template><template v-if="proxy.lanView.kind === 'multi'">{{ a.title }} — </template><code class="mono lan-addr">{{ a.addr }}</code><template v-if="proxy.lanView.kind === 'single'">{{ " " }}<small class="lan-iface">({{ a.title }})</small></template></template>{{ HOME_LAN_TYPE }}</span> <button type="button" class="btn btn-sm" :id="COPY.lan[0]" :aria-label="copyAriaLabel('lan', form.browser.copied)" @click="h.copy('lan')">{{ form.browser.copied === "lan" ? HOME_COPIED : COPY.lan[1] }}</button><template v-if="proxy.lanView.hint"><br><span class="hint" id="proxy-lan-hint">{{ proxy.lanView.hint }}</span></template>
      </p>
      <p v-if="!form.exitChoice && router" class="hint" id="pac-no-exit">{{ PAC_NO_EXIT_NOTE }}</p>
      <template v-if="scope === 'system'">
        <span class="ui-label" id="os-label">{{ OS_LABEL }}</span>
        <ChoiceGroup group-id="os-seg" :label="HOME_OS_GROUP_LABEL" layout="grid" :options="osChoices" :picked="proxy.os" @pick="(id) => h.pickOs(id as Parameters<typeof h.pickOs>[0])" />
        <ol v-if="proxy.pac.steps.length" class="steps-list" id="pac-steps">
          <li v-for="(t, i) in proxy.pac.steps" :key="i">{{ t }}</li>
        </ol>
        <p class="hint" id="pac-os-note" :hidden="!proxy.pac.note">{{ proxy.pac.note }}</p>
        <p v-for="(t, i) in proxy.pac.small" :key="i" class="hint pac-small">{{ t }}</p>
      </template>
      <template v-else-if="scope === 'browser'">
        <span class="ui-label" id="browser-label">{{ BROWSER_LABEL }}</span>
        <ChoiceGroup group-id="browser-seg" label-id="browser-label" layout="grid" :options="browserChoices" :picked="browserKind" @pick="(id) => h.pickWizBrowser(id as Parameters<typeof h.pickWizBrowser>[0])" />
        <ol v-if="browserKind === 'firefox'" id="firefox-steps">
          <li v-for="(t, i) in FIREFOX_STEPS" :key="i">{{ t }}</li>
        </ol>
        <div v-else id="browser-other-steps">
          <p class="hint">{{ OTHER_BROWSER_NO_PROXY }}</p>
          <p class="hint">{{ OTHER_BROWSER_EASIEST }} <button type="button" class="link-more" id="browser-to-system" @click="pickWhat(form, h.pickScope, 'proxy')">{{ WHAT_PROXY }}</button> above.</p>
          <p class="hint">{{ OTHER_BROWSER_EXTENSION }}</p>
          <p class="hint">{{ OTHER_BROWSER_SAFARI }}</p>
        </div>
      </template>
    </template>
    <ManualSetup v-if="what && scope && !viaTunnel" />
    <p class="hint"><button type="button" class="link-more" @click="h.setMark('browser')">{{ WIZARD_AGAIN }}</button></p>
    </template>
    </Stack>
  </Card>
</template>
