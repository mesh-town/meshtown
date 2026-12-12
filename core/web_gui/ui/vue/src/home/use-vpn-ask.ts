/* The "turn on the virtual network" button of the state panel on Home: wanted when the VPN tile is chosen,
 * busy while the request is in flight, failed when the system refused. */

import { computed, ref, watch } from "vue";
import type { ComputedRef } from "vue";
import type { Store } from "../core/store.ts";
import type { HomeForm } from "./home-actions.ts";
import { setTunnel } from "./tunnel-actions.ts";
import { whatShown } from "./pick-what.ts";
import { tunnelOffered } from "./wizard/what-options.ts";

export interface VpnAsk {
  ask: ComputedRef<{ wanted: boolean; busy: boolean; failed: boolean }>;
  turnVpnOn: () => Promise<void>;
}

// After the write the node still shows the old state until a poll that started after the write answers.
// The panel keeps "turning on" for that time, and at most this long if the node never reports a change.
export const VPN_SETTLE_MS = 5000;

export function useVpnAsk(store: Store, form: HomeForm): VpnAsk {
  const busy = ref(false);
  const failed = ref(false);
  const settling = ref(false);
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
  const wanted = computed(() => whatShown(form.browser, tunnelOffered(store), store.state?.tunnel?.status === "on") === "tunnel");
  const ask = computed(() => ({ wanted: wanted.value, busy: busy.value || settling.value, failed: failed.value }));
  async function turnVpnOn(): Promise<void> {
    busy.value = true;
    failed.value = false;
    failed.value = (await setTunnel(store, true)) !== "";
    busy.value = false;
    if (failed.value || store.state?.tunnel?.enabled === true) return;
    settling.value = true;
    settleTimer = setTimeout(settle, VPN_SETTLE_MS);
  }
  return { ask, turnVpnOn };
}
