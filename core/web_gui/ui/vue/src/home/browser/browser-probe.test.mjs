/* `browser-probe.ts` and `use-browser-probe.ts`: the probe id, the three results, when the probe applies, the 15 s gap. */

import { afterEach, describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { probeApplies, probeId, runProbe } from "./browser-probe.ts";
import { browserProbe, refreshProbe, resetBrowserProbe } from "./use-browser-probe.ts";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
  resetBrowserProbe();
});

function deps(over = {}) {
  const calls = { fetch: [], api: [] };
  const d = {
    fetch: (url, init) => (calls.fetch.push({ url, init }), Promise.resolve()),
    api: (method, path) => (calls.api.push({ method, path }), Promise.resolve({ seen: true })),
    protocol: "http:",
    fill: (bytes) => bytes.fill(0xab),
    ...over,
  };
  return { d, calls };
}

const ON = { socks: { enabled: true }, network: { id_hex: "n" } };

describe("browser probe", () => {
  it("probe_id_is_32_lower_hex", () => {
    const bytes = Uint8Array.from({ length: 16 }, (_, i) => i * 17);
    assert.match(probeId(bytes), /^[0-9a-f]{32}$/);
    assert.equal(probeId(new Uint8Array(16)), "0".repeat(32));
  });

  it("connected_when_api_says_seen", async () => {
    const { d, calls } = deps();
    assert.equal(await runProbe(d), "connected");
    assert.equal(calls.fetch[0].url, "http://meshtown/_probe/" + "ab".repeat(16));
    assert.equal(calls.fetch[0].init.mode, "no-cors");
    assert.equal(calls.fetch[0].init.cache, "no-store");
    assert.equal(calls.api[0].path, "/api/browser-probe?id=" + "ab".repeat(16));
  });

  it("not_connected_when_api_says_not_seen", async () => {
    const { d } = deps({ api: () => Promise.resolve({ seen: false }) });
    assert.equal(await runProbe(d), "not-connected");
  });

  it("fetch_rejected_still_asks_api", async () => {
    const { d, calls } = deps({ fetch: () => Promise.reject(new TypeError("blocked")) });
    assert.equal(await runProbe(d), "connected");
    assert.equal(calls.api.length, 1);
  });

  it("fetch_timeout_4s_still_asks_api", async () => {
    vi.useFakeTimers();
    const { d, calls } = deps({ fetch: () => new Promise(() => {}) });
    const run = runProbe(d);
    await vi.advanceTimersByTimeAsync(3900);
    assert.equal(calls.api.length, 0);
    await vi.advanceTimersByTimeAsync(200);
    assert.equal(await run, "connected");
    assert.equal(calls.api.length, 1);
  });

  it("api_error_is_unknown", async () => {
    const { d } = deps({ api: () => Promise.reject(new Error("down")) });
    assert.equal(await runProbe(d), "unknown");
  });

  it("non_http_page_is_unknown_without_requests", async () => {
    for (const protocol of ["https:", "about:", "file:"]) {
      const { d, calls } = deps({ protocol });
      assert.equal(await runProbe(d), "unknown", protocol);
      assert.equal(calls.fetch.length + calls.api.length, 0, protocol);
    }
  });

  it("probe_runs_without_stored_token", async () => {
    vi.stubGlobal("sessionStorage", { getItem: () => null, setItem() {}, removeItem() {}, clear() {} });
    const { d, calls } = deps({ protocol: "http:" });
    assert.equal(await runProbe(d), "connected");
    assert.equal(calls.fetch.length, 1);
    assert.equal(calls.api.length, 1);
  });

  it("applies_false_when_proxy_off_or_no_net_or_tunnel_on_or_in_app", () => {
    assert.equal(probeApplies(ON, false), true);
    assert.equal(probeApplies({ ...ON, socks: { enabled: false } }, false), false);
    assert.equal(probeApplies({ socks: { enabled: true } }, false), false);
    assert.equal(probeApplies({ ...ON, tunnel: { status: "on" } }, false), false);
    assert.equal(probeApplies({ ...ON, tunnel: { status: "off" } }, false), true);
    assert.equal(probeApplies(ON, true), false);
    assert.equal(probeApplies(null, false), false);
  });

  it("refresh_skips_within_15s_unless_force", async () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 Firefox/120.0" });
    let t = 100_000;
    let runs = 0;
    const rd = { run: async () => (runs++, "connected"), now: () => t };
    const store = { state: ON };
    await refreshProbe(store, {}, rd);
    assert.equal(runs, 1);
    assert.equal(browserProbe.state, "connected");
    t += 14_000;
    await refreshProbe(store, {}, rd);
    assert.equal(runs, 1);
    await refreshProbe(store, { force: true }, rd);
    assert.equal(runs, 2);
    t += 16_000;
    await refreshProbe(store, {}, rd);
    assert.equal(runs, 3);
  });

  it("a check that does not apply does not hold the 15 s gap", async () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 Firefox/120.0" });
    let runs = 0;
    const rd = { run: async () => (runs++, "connected"), now: () => 100_000 };
    await refreshProbe({ state: null }, {}, rd);
    assert.equal(runs, 0);
    assert.equal(browserProbe.state, "unknown");
    await refreshProbe({ state: ON }, {}, rd);
    assert.equal(runs, 1);
    assert.equal(browserProbe.state, "connected");
  });
});
