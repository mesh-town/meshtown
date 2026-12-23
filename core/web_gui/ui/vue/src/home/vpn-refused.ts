/* The node reports a refused administrator prompt (the system dialog was cancelled) with this text.
 * The Rust test `refused_text_is_what_the_page_matches` in `core/tunnel/elevate/command_tests.rs` keeps the text. */

import { effectScope, ref, watch } from "vue";
import type { Ref } from "vue";
import type { Store } from "../core/store.ts";
import { setTunnel } from "./tunnel-actions.ts";

export const PROMPT_REFUSED = "the administrator prompt was refused";

/** The tunnel failed because the person refused the prompt. The node writes "off" itself, so the wish may be off already. */
export function promptRefused(store: Store): boolean {
  const tunnel = store.state?.tunnel;
  return tunnel?.status === "error" && (tunnel.error ?? "").startsWith(PROMPT_REFUSED);
}

const marks = new WeakMap<Store, Ref<boolean>>();

/** True after a refused prompt until the next turn-on. The first call for a store starts the watch; it lives as long as the page,
 * so the Home panel, the Home apps block and the Apps tab show the same refusal, and the page writes "off" once. */
export function vpnRefusal(store: Store): Ref<boolean> {
  const known = marks.get(store);
  if (known) return known;
  const refused = ref(false);
  marks.set(store, refused);
  effectScope(true).run(() => watchRefusal(store, refused));
  return refused;
}

// A refusal: remember it and write "off" once per error, so a restart does not open the window again.
function watchRefusal(store: Store, refused: Ref<boolean>): void {
  watch(
    () => promptRefused(store),
    (now) => {
      if (!now) return;
      refused.value = true;
      // A node that still holds the wish "on" (an older one) is told "off"; a current node has written it.
      if (store.state?.tunnel?.enabled === true) void setTunnel(store, false);
    },
    { immediate: true },
  );
  watch(
    () => store.state?.tunnel?.status,
    (status) => (status === "starting" || status === "on") && (refused.value = false),
  );
}
