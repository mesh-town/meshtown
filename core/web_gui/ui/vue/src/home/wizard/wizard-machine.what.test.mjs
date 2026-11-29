/* The "what" event of the wizard machine: one question, three answers, and where the cursor goes. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { applyEvent, ctxOf, freshCursor, stepOf } from "./wizard-machine.ts";
import { wizardPath } from "./wizard-steps.ts";

const env = (over = {}) => ({ hasNet: true, inApp: false, proxyOn: true, mark: null, lan: "none", uaOs: "windows", tunnel: true, ...over });
const state = (over = {}) => ({ scope: null, os: null, pick: null, ...freshCursor(), ...over });
const what = (s, e, value) => applyEvent(s, e, { kind: "what", value });

describe("the what event", () => {
  it("sets the scope and the mode", () => {
    const e = env();
    const s = state({ at: "scope" });
    assert.deepEqual([what(s, e, "browser").scope, what(s, e, "browser").mode], ["browser", undefined]);
    assert.deepEqual([what(s, e, "proxy").scope, what(s, e, "proxy").mode], ["system", "proxy"]);
    assert.deepEqual([what(s, e, "tunnel").scope, what(s, e, "tunnel").mode], ["system", "tunnel"]);
  });

  it("from the scope row: proxy goes to the instruction, VPN to the VPN row", () => {
    const e = env();
    const s = state({ at: "scope" });
    assert.equal(stepOf(what(s, e, "proxy"), e), "guide");
    assert.equal(stepOf(what(s, e, "tunnel"), e), "on", "the Apps row is answered by default: the cursor opens the Turn on row");
  });

  it("from the VPN row the proxy tile leads to the instruction; from the instruction the VPN tile leads back", () => {
    const e = env();
    const vpn = what(state({ at: "scope" }), e, "tunnel");
    const proxy = what(vpn, e, "proxy");
    assert.equal(stepOf(proxy, e), "guide");
    assert.equal(stepOf(what(proxy, e, "tunnel"), e), "on");
    assert.equal(applyEvent(vpn, e, { kind: "next" }).at, "on", "the last step: next stays");
  });

  it("toSystem sets the proxy mode", () => {
    const s = applyEvent(state({ scope: "browser", at: "guide" }), env(), { kind: "toSystem" });
    assert.equal(s.mode, "proxy");
    assert.equal(s.scope, "system");
  });
});

describe("ctxOf: the VPN flag", () => {
  const s = state({ scope: "system" });
  it("only when the node reports it and the page is open on Windows or macOS", () => {
    assert.equal(ctxOf(s, env()).tunnel, true);
    assert.equal(ctxOf(s, env({ tunnel: false })).tunnel, false);
    assert.equal(ctxOf(s, env({ uaOs: "mac" })).tunnel, true);
    assert.equal(ctxOf(s, env({ uaOs: "android" })).tunnel, false);
    assert.equal(ctxOf(s, env({ uaOs: "linux" })).tunnel, false);
  });

  it("a stored VPN answer on a linux page gives the proxy path", () => {
    const linux = state({ scope: "system", mode: "tunnel", at: "scope" });
    assert.ok(wizardPath(ctxOf(linux, env({ uaOs: "linux" }))).includes("os"));
  });
});
