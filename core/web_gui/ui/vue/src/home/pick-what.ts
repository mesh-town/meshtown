/* The tiles of the Overview card: which one is shown as chosen and what a click writes into the card's answers. */

import type { ProxyScope } from "./browser/proxy-scope.ts";
import type { WhatId } from "./wizard/wizard-steps.ts";

interface Answers {
  scope: ProxyScope | null;
  mode: "proxy" | "tunnel" | null;
}

/** The chosen tile: the saved answers; with no mode chosen yet and the VPN on, the VPN. A VPN that is not offered never shows. */
export function whatShown(a: Answers, offered: boolean, vpnOn: boolean): WhatId | null {
  if (offered && (a.mode === "tunnel" || (a.mode === null && vpnOn))) return "tunnel";
  if (a.scope === "browser") return "browser";
  return a.scope === "system" ? "proxy" : null;
}

const PATCH: Record<WhatId, Answers> = {
  browser: { scope: "browser", mode: "proxy" },
  proxy: { scope: "system", mode: "proxy" },
  tunnel: { scope: "system", mode: "tunnel" },
};

/** Writes both answers the way the setup wizard does; `setScope` also remembers the scope on the page. */
export function pickWhat(form: { browser: Answers }, setScope: (scope: ProxyScope) => void, id: WhatId): void {
  const patch = PATCH[id];
  setScope(patch.scope!);
  form.browser.mode = patch.mode;
}
