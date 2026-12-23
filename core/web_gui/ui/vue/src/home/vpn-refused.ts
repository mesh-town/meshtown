/* The node reports a refused administrator prompt (the system dialog was cancelled) with this text.
 * The Rust test `refused_text_is_what_the_page_matches` in `core/tunnel/elevate/command_tests.rs` keeps the text. */

import type { Store } from "../core/store.ts";

export const PROMPT_REFUSED = "the administrator prompt was refused";

/** The tunnel failed because the person refused the prompt, and the wish to turn it on is still saved. */
export function promptRefused(store: Store): boolean {
  const tunnel = store.state?.tunnel;
  return tunnel?.status === "error" && tunnel.enabled === true && (tunnel.error ?? "").startsWith(PROMPT_REFUSED);
}
