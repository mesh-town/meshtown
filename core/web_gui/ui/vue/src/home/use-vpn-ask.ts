/* The "turn on the virtual network" button of the state panel on Home: wanted when the VPN tile is chosen,
 * busy while the request is in flight, failed when the system refused. */

import { computed, ref, watch } from "vue";
import type { ComputedRef } from "vue";
import type { Store } from "../core/store.ts";
import type { HomeForm } from "./home-actions.ts";
import { setTunnel } from "./tunnel-actions.ts";
import { whatShown } from "./pick-what.ts";
import { tunnelOffered } from "./wizard/what-options.ts";
import { promptRefused } from "./vpn-refused.ts";

export interface VpnAsk {
  ask: ComputedRef<{ wanted: boolean; busy: boolean; failed: boolean; refused: boolean }>;
  turnVpnOn: () => Promise<void>;
  /** Drop the wish: closes the password window and stops the turn-on. */
  cancelVpn: () => Promise<void>;
}

// After the write the node still shows the old state until a poll that started after the write answers.
// The panel keeps "turning on" for that time, and at most this long if the node never reports a change.
export const VPN_SETTLE_MS = 5000;

export function useVpnAsk(store: Store, form: HomeForm): VpnAsk {
  const busy = ref(false);
  const failed = ref(false);
  const settling = ref(false);
  const refused = ref(false);
  // "Cancel" counts a new attempt: the answer of a turn-on write sent before it is out of date.
  let attempt = 0;
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  const settle = (): void => {
    clearTimeout(settleTimer);
    settling.value = false;
  };
  // The state the poll brings: the node took the write (`enabled`) or left `off`; an older answer shows neither.
  watch(
    () => store.state?.tunnel?.enabled === true || store.state?.tunnel?.status !== "off",
    (took) => took && settle(),
  );
  // A refusal: remember it and write "off" once per error, so a restart does not open the window again.
  watch(
    () => promptRefused(store),
    (now) => {
      if (!now) return;
      refused.value = true;
      void setTunnel(store, false);
    },
    { immediate: true },
  );
  watch(
    () => store.state?.tunnel?.status,
    (status) => (status === "starting" || status === "on") && (refused.value = false),
  );
  const wanted = computed(() => whatShown(form.browser, tunnelOffered(store), store.state?.tunnel?.status === "on") === "tunnel");
  const ask = computed(() => ({ wanted: wanted.value, busy: busy.value || settling.value, failed: failed.value, refused: refused.value }));
  async function turnVpnOn(): Promise<void> {
    busy.value = true;
    failed.value = false;
    refused.value = false;
    const mine = attempt;
    const answer = await setTunnel(store, true);
    if (mine !== attempt) return;
    failed.value = answer !== "";
    busy.value = false;
    if (failed.value || store.state?.tunnel?.enabled === true) return;
    settling.value = true;
    settleTimer = setTimeout(settle, VPN_SETTLE_MS);
  }
  async function cancelVpn(): Promise<void> {
    attempt += 1;
    busy.value = false;
    failed.value = false;
    settle();
    await setTunnel(store, false);
  }
  return { ask, turnVpnOn, cancelVpn };
}
