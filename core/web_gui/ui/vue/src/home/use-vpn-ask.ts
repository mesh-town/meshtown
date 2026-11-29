/* The "turn on the virtual network" button of the state panel on Home: wanted when the VPN tile is chosen,
 * busy while the request is in flight, failed when the system refused. */

import { computed, ref } from "vue";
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

export function useVpnAsk(store: Store, form: HomeForm): VpnAsk {
  const busy = ref(false);
  const failed = ref(false);
  const wanted = computed(() => whatShown(form.browser, tunnelOffered(store), store.state?.tunnel?.status === "on") === "tunnel");
  const ask = computed(() => ({ wanted: wanted.value, busy: busy.value, failed: failed.value }));
  async function turnVpnOn(): Promise<void> {
    busy.value = true;
    failed.value = false;
    failed.value = (await setTunnel(store, true)) !== "";
    busy.value = false;
  }
  return { ask, turnVpnOn };
}
