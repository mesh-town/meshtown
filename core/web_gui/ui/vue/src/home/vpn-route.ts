/* The context of the state panel on Home: with one network it only says whether the VPN is on and which apps it carries. */

import type { Store } from "../core/store.ts";
import { appsMode } from "./apps-mode.ts";
import type { PanelCtx } from "./home-view.ts";

/** The VPN is on: which apps go through it; otherwise null. */
export function vpnRoute(store: Store): "all" | "selected" | null {
  return store.state?.tunnel?.status === "on" ? appsMode(store.config?.tunnel) : null;
}

/** The one-network context of the panel. */
export function singlePanelCtx(store: Store): PanelCtx {
  return { multi: false, netOf: () => null, vpn: vpnRoute(store) };
}
