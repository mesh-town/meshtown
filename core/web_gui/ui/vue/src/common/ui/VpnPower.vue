<script setup lang="ts">
// The virtual-network power block: the state in words, why it matters, and the one button that fits the state.
// Used in the setup wizard; the node page and the apps list get it later.
import { computed, inject, ref } from "vue";
import {
  TUNNEL_TRY_AGAIN, TUNNEL_TURN_ON, TUNNEL_USE_PROXY, VPN_POWER_CHOOSE_EXIT, VPN_POWER_ERROR_FALLBACK, VPN_POWER_ERROR_TITLE, VPN_POWER_NO_EXIT_NOTE, VPN_POWER_NO_EXIT_NOTE_DOWN, VPN_POWER_NO_EXIT_TITLE, VPN_POWER_NO_EXIT_TITLE_DOWN, VPN_POWER_NO_EXIT_TITLE_DOWN_STRICT, TUNNEL_REPAIR, VPN_POWER_REPAIR_NOTE, VPN_POWER_REPAIR_TITLE,
  VPN_POWER_OFF_NOTE, VPN_POWER_OFF_NOTE_PROXY, VPN_POWER_OFF_TITLE, VPN_POWER_ON_ALL, VPN_POWER_ON_CHOSEN, VPN_POWER_ON_TITLE, VPN_POWER_STARTING_NOTE, VPN_POWER_STARTING_TITLE, VPN_POWER_TURN_OFF, VPN_POWER_CANCEL,
} from "../pac-texts.ts";
import { peerLabel } from "../words.ts";
import { STORE_KEY } from "../../core/store.ts";
import { appsMode } from "../../home/apps-mode.ts";
import { repairTunnel, setTunnel } from "../../home/tunnel-actions.ts";
import { proxyView } from "../../home/browser/browser-setup.ts";
import { canTurnOff as ruleTurnOff, tunnelView } from "../../home/tunnel-toggle.ts";
import { vpnRefusal } from "../../home/vpn-refused.ts";
import { HOME_VPN_REFUSED_SUB } from "../../home/home-card-texts.ts";

const props = defineProps<{ context: "wizard" | "home" | "apps"; blocked?: string; quiet?: boolean }>();
const emit = defineEmits<{ exit: []; proxy: [] }>();
const store = inject(STORE_KEY)!;
const view = computed(() => tunnelView(store.state));
const busy = ref(false);
const actionError = ref("");
// The person refused the administrator prompt: the block says "off" and why, not an error.
const refused = vpnRefusal(store);
const peers = computed(() => store.state?.peers || []);
const exitName = computed(() => {
  const active = (store.state?.route?.exits || []).find((e) => e.active);
  return active ? peerLabel(active, false, peers.value) : "";
});
type Kind = "off" | "starting" | "on" | "no-exit" | "error" | "repair";
const kind = computed<Kind>(() => {
  const v = view.value;
  if ((v?.failed && !refused.value) || actionError.value) return "error";
  if (v?.repair) return "repair";
  if (v?.disabled) return "starting";
  if (!v?.running) return "off";
  return exitName.value ? "on" : "no-exit";
});
const reason = computed(() => actionError.value || store.state?.tunnel?.error || VPN_POWER_ERROR_FALLBACK);
const holdError = computed(() => (kind.value === "error" ? "" : store.state?.tunnel?.hold_error || ""));
const chosen = computed(() => appsMode(store.config?.tunnel) === "selected");
// The chosen exit is offline: the title says what the apps do meanwhile.
const exitDown = computed(() => store.state?.route?.state === "unavailable");
const strict = computed(() => store.state?.socks?.strict === true);
const noExitTitle = computed(() => (!exitDown.value ? VPN_POWER_NO_EXIT_TITLE : strict.value ? VPN_POWER_NO_EXIT_TITLE_DOWN_STRICT : VPN_POWER_NO_EXIT_TITLE_DOWN));
const TITLES: Record<Kind, () => string> = {
  off: () => VPN_POWER_OFF_TITLE, starting: () => VPN_POWER_STARTING_TITLE, on: () => VPN_POWER_ON_TITLE, "no-exit": () => noExitTitle.value, error: () => VPN_POWER_ERROR_TITLE, repair: () => VPN_POWER_REPAIR_TITLE,
};
const offNote = computed(() => (refused.value ? HOME_VPN_REFUSED_SUB : proxyView(store.state).on ? VPN_POWER_OFF_NOTE_PROXY : VPN_POWER_OFF_NOTE));
const NOTES: Record<Kind, () => string> = {
  off: () => offNote.value, starting: () => VPN_POWER_STARTING_NOTE, "no-exit": () => (exitDown.value ? VPN_POWER_NO_EXIT_NOTE_DOWN : VPN_POWER_NO_EXIT_NOTE), error: () => reason.value, repair: () => VPN_POWER_REPAIR_NOTE,
  on: () => (chosen.value ? VPN_POWER_ON_CHOSEN(exitName.value) : VPN_POWER_ON_ALL(exitName.value)),
};
const title = computed(() => TITLES[kind.value]());
const note = computed(() => NOTES[kind.value]());
// `quiet`: the panel above already speaks about the network, so only the on and no-exit states keep their block.
const hidden = computed(() => props.quiet === true && (kind.value === "off" || kind.value === "error"));
// `quiet` in `starting`: the words stay hidden, the Cancel button stays.
const wordsHidden = computed(() => props.quiet === true && kind.value === "starting");
const canTurnOff = computed(() => ruleTurnOff(view.value));

async function repair(): Promise<void> {
  busy.value = true;
  actionError.value = await repairTunnel();
  busy.value = false;
}

async function run(enabled: boolean): Promise<void> {
  busy.value = true;
  actionError.value = "";
  if (enabled) refused.value = false;
  actionError.value = await setTunnel(store, enabled);
  busy.value = false;
}
</script>

<template>
  <div v-if="view && !hidden" id="vpn-power" class="vpn-power" :class="`vpn-power--${kind}`" :data-context="context" :data-state="kind">
    <div v-if="!wordsHidden" class="vpn-power__text">
      <p id="tunnel-state" class="vpn-power__title"><span v-if="kind === 'starting'" class="spinner" aria-hidden="true"></span>{{ title }}</p>
      <p class="hint vpn-power__note" :class="{ 'field-error-text': kind === 'error' }" :role="kind === 'error' ? 'alert' : undefined">{{ note }}</p>
      <p v-if="holdError" id="vpn-power-hold-error" class="hint field-error-text" role="alert">{{ holdError }}</p>
      <p v-if="blocked && (kind === 'off' || kind === 'error')" id="vpn-power-blocked" class="hint vpn-power__blocked">{{ blocked }}</p>
    </div>
    <div class="vpn-power__action">
      <button v-if="kind === 'off' || kind === 'error'" type="button" class="btn btn-primary" id="tunnel-turn-on" :disabled="busy || !!blocked" :aria-describedby="blocked ? 'vpn-power-blocked' : undefined" @click="run(true)">{{ kind === "error" ? TUNNEL_TRY_AGAIN : TUNNEL_TURN_ON }}</button>
      <button v-if="kind === 'repair'" type="button" class="btn btn-primary" id="tunnel-repair" :disabled="busy" @click="repair()">{{ TUNNEL_REPAIR }}</button>
      <button v-if="kind === 'error' && context === 'wizard'" type="button" class="link-more" id="tunnel-use-proxy" @click="emit('proxy')">{{ TUNNEL_USE_PROXY }}</button>
      <button v-if="kind === 'no-exit'" type="button" class="link-more" id="tunnel-choose-exit" @click="emit('exit')">{{ VPN_POWER_CHOOSE_EXIT }}</button>
      <button v-if="kind === 'starting'" type="button" class="btn" id="tunnel-cancel" :disabled="busy" @click="run(false)">{{ VPN_POWER_CANCEL }}</button>
      <button v-if="canTurnOff" type="button" class="btn" id="tunnel-turn-off" :disabled="busy" @click="run(false)">{{ VPN_POWER_TURN_OFF }}</button>
    </div>
  </div>
</template>
