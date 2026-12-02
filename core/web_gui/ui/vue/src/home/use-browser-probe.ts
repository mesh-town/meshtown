// The shared state of the "browser connected" check and its schedule. The Diagnostics section can read `browserProbe` too.

import { computed, onMounted, onUnmounted, reactive, watch } from "vue";
import type { Store } from "../core/store.ts";
import { getToken } from "../core/token.ts";
import { probeApplies, runProbe, type ProbeResult } from "./browser-probe.ts";

export const MIN_GAP_MS = 15_000;
export const RECHECK_MS = 60_000;

export const browserProbe = reactive<{ state: ProbeResult; checkedAt: number }>({ state: "unknown", checkedAt: 0 });

export interface RefreshDeps {
  run: () => Promise<ProbeResult>;
  now: () => number;
}

// Without a token every node request fails: there is nothing to ask.
const runWithToken = async (): Promise<ProbeResult> => (getToken() ? runProbe() : "unknown");

let busy = false;

export function resetBrowserProbe(): void {
  busy = false;
  browserProbe.state = "unknown";
  browserProbe.checkedAt = 0;
}

/** One check at a time; without `force` not more often than every 15 s. */
export async function refreshProbe(
  store: Store,
  opts: { force?: boolean } = {},
  deps: RefreshDeps = { run: runWithToken, now: Date.now },
): Promise<void> {
  if (busy) return;
  const now = deps.now();
  if (!opts.force && now - browserProbe.checkedAt < MIN_GAP_MS) return;
  busy = true;
  try {
    browserProbe.state = probeApplies(store.state) ? await deps.run() : "unknown";
    browserProbe.checkedAt = deps.now();
  } finally {
    busy = false;
  }
}

const tabVisible = (): boolean => typeof document === "undefined" || document.visibilityState !== "hidden";

/** For the card: checks on show, on return to the tab, when the conditions change, and every minute while connected. */
export function useBrowserProbe(store: Store) {
  const applies = computed(() => probeApplies(store.state));
  const shown = computed<ProbeResult>(() => (applies.value ? browserProbe.state : "unknown"));
  const onVisible = (): void => {
    if (tabVisible()) void refreshProbe(store);
  };
  let timer: ReturnType<typeof setInterval> | undefined;
  onMounted(() => {
    void refreshProbe(store);
    document.addEventListener("visibilitychange", onVisible);
    timer = setInterval(() => {
      if (browserProbe.state === "connected" && tabVisible()) void refreshProbe(store, { force: true });
    }, RECHECK_MS);
  });
  onUnmounted(() => {
    document.removeEventListener("visibilitychange", onVisible);
    clearInterval(timer);
  });
  watch(applies, () => void refreshProbe(store, { force: true }));
  return { shown };
}
