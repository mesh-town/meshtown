// Writes of the tunnel: the switch is the `tunnel.enabled` field, the repair is its own route.

import { api as coreApi } from "../core/api.ts";
import type { ApiFn } from "../core/api.ts";
import { fieldErrorText, saveConfigFields } from "../core/save-config.ts";
import type { Store } from "../core/store.ts";
import { TUNNEL_ACTION_FAILED } from "../common/pac-texts.ts";

/** Turns the tunnel on or off; returns an error text, or "" when the node took the write. */
export async function setTunnel(store: Store, enabled: boolean): Promise<string> {
  const changes = { "tunnel.enabled": enabled };
  const res = await saveConfigFields(store, changes);
  return res.ok ? "" : fieldErrorText(res.error, changes);
}

/** Restores the network settings left by a previous run; returns an error text, or "". */
export async function repairTunnel(api: ApiFn = coreApi): Promise<string> {
  return api("POST", "/api/tunnel/repair").then(() => "", () => TUNNEL_ACTION_FAILED);
}
