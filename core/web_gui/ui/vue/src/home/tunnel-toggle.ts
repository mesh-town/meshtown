// The tunnel on the node page and in the wizard: what the switch and its caption show for the node's `tunnel` block.
// Pure functions; a node without the block (a build without the tunnel, an older node) has no tunnel view at all.

import type { NodeState } from "../core/api-types-state.ts";
import { appsMode, type AppsMode } from "./apps-mode.ts";
import {
  TUNNEL_STATE_ERROR, TUNNEL_STATE_OFF, TUNNEL_STATE_ON, TUNNEL_STATE_ON_CHOSEN, TUNNEL_STATE_ON_IFACE, TUNNEL_STATE_STARTING,
} from "../common/pac-texts.ts";

export interface TunnelView {
  /** The switch position: the user asked for it and it did not fail. */
  checked: boolean;
  /** The tunnel is really up: the node reported `on` (not merely asked for). */
  running: boolean;
  /** No clicks while the node is turning the tunnel on. */
  disabled: boolean;
  label: string;
  failed: boolean;
  repair: boolean;
}

/**
 * `mode` is the saved apps mode the page reads from the settings; "all" when the settings are not loaded yet.
 * A bare saved list is still accepted (a non-empty one means "selected") for callers that have no mode at hand.
 */
export function tunnelView(state: Pick<NodeState, "tunnel"> | null | undefined, mode: AppsMode | readonly string[] | null = "all"): TunnelView | null {
  const t = state?.tunnel;
  if (!t) return null;
  const failed = t.status === "error";
  const repair = t.status === "needs_repair";
  return {
    checked: t.enabled && !failed && !repair,
    running: t.status === "on",
    disabled: t.status === "starting",
    label: labelOf(t.status, t.iface, t.error, modeOf(mode) === "selected"),
    failed,
    repair,
  };
}

function labelOf(status: string, iface: string | null, error: string | null, chosen: boolean): string {
  if (status === "starting") return TUNNEL_STATE_STARTING;
  if (status === "on") return iface ? TUNNEL_STATE_ON_IFACE(iface, chosen) : chosen ? TUNNEL_STATE_ON_CHOSEN : TUNNEL_STATE_ON;
  return status === "error" ? TUNNEL_STATE_ERROR(error) : TUNNEL_STATE_OFF;
}

function modeOf(mode: AppsMode | readonly string[] | null): AppsMode {
  return Array.isArray(mode) ? appsMode({ apps: [...mode] }) : ((mode as AppsMode | null) ?? "all");
}
