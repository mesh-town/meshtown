// The page asks its own browser whether it reaches the node through the proxy: it requests a probe address that
// only the proxy answers, then asks the node whether the proxy saw that request. Pure functions; the effects come
// in as `deps`.

import type { NodeState } from "../../core/api-types-state.ts";
import { api, type ApiFn } from "../../core/api.ts";
import { inAppPage } from "./browser-setup.ts";

export type ProbeResult = "connected" | "not-connected" | "unknown";

export const PROBE_FETCH_MS = 4000;
const PROBE_HOST = "http://meshtown";

export interface ProbeDeps {
  fetch: (url: string, init: RequestInit) => Promise<unknown>;
  api: ApiFn;
  /** The page protocol, for example `http:`. */
  protocol: string;
  fill: (bytes: Uint8Array<ArrayBuffer>) => void;
}

export function probeId(bytes: Uint8Array): string {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The probe makes sense only with the proxy on, a network, no tunnel and a page outside the app. */
export function probeApplies(state: Partial<NodeState> | null | undefined, inApp: boolean = inAppPage()): boolean {
  if (inApp || !state) return false;
  return state.socks?.enabled === true && !!state.network && state.tunnel?.status !== "on";
}

function defaultDeps(): ProbeDeps {
  return {
    fetch: (url, init) => fetch(url, init),
    api,
    protocol: typeof location === "undefined" ? "http:" : location.protocol,
    fill: (bytes) => void crypto.getRandomValues(bytes),
  };
}

// The result of the request is not used: a refusal and a timeout are normal when the proxy is not in the way.
async function sendProbe(deps: ProbeDeps, id: string): Promise<void> {
  const ctl = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<void>((done) => {
    timer = setTimeout(() => {
      ctl.abort();
      done();
    }, PROBE_FETCH_MS);
  });
  const sent = Promise.resolve()
    .then(() => deps.fetch(`${PROBE_HOST}/_probe/${id}`, { mode: "no-cors", cache: "no-store", signal: ctl.signal }))
    .then(() => undefined, () => undefined);
  await Promise.race([sent, late]);
  clearTimeout(timer);
}

// Only a plain `http:` page can reach the probe address: other protocols (https, file, about) give "unknown".
// The check does not need a stored token: a page opened by a one-time link works by cookie session.
export async function runProbe(deps: ProbeDeps = defaultDeps()): Promise<ProbeResult> {
  if (deps.protocol !== "http:") return "unknown";
  const bytes = new Uint8Array(16);
  deps.fill(bytes);
  const id = probeId(bytes);
  await sendProbe(deps, id);
  try {
    const reply = await deps.api<{ seen?: unknown }>("GET", `/api/browser-probe?id=${id}`);
    if (reply?.seen === true) return "connected";
    return reply?.seen === false ? "not-connected" : "unknown";
  } catch {
    return "unknown";
  }
}
