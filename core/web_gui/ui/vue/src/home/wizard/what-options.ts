/* The tiles of the one question "What should go through Mesh Town?", shared by the setup wizard and the Overview card. */

import type { Store } from "../../core/store.ts";
import { detectOs } from "../browser-setup.ts";
import { tunnelView } from "../tunnel-toggle.ts";
import { WHAT_BROWSER, WHAT_BROWSER_NOTE, WHAT_PROXY, WHAT_PROXY_NOTE, WHAT_TUNNEL, WHAT_TUNNEL_ADMIN, WHAT_TUNNEL_NOTE } from "./mode-texts.ts";
import { tunnelOs } from "./tunnel-os.ts";
import type { WhatId } from "./wizard-steps.ts";

export interface WhatOption {
  id: WhatId;
  domId: string;
  label: string;
  note: string;
  warn?: string;
}

/** The tiles in order; the VPN tile only where the VPN is offered. The administrator-rights line goes once the VPN is running (`running`). */
export function whatOptions(tunnel: boolean, running = false): WhatOption[] {
  const base: WhatOption[] = [
    { id: "browser", domId: "scope-browser", label: WHAT_BROWSER, note: WHAT_BROWSER_NOTE },
    { id: "proxy", domId: "scope-system", label: WHAT_PROXY, note: WHAT_PROXY_NOTE },
  ];
  return tunnel ? [...base, { id: "tunnel", domId: "scope-tunnel", label: WHAT_TUNNEL, note: WHAT_TUNNEL_NOTE, warn: running ? undefined : WHAT_TUNNEL_ADMIN }] : base;
}

const userAgent = (): string => (typeof navigator === "undefined" ? "" : navigator.userAgent || "");

/** The VPN can be turned on from this page: the node has the block, reports it available, and the page runs on Windows or macOS. */
export function tunnelOffered(store: Store): boolean {
  return tunnelView(store.state) !== null && store.config?.tunnel?.available === true && tunnelOs(detectOs(userAgent()));
}
