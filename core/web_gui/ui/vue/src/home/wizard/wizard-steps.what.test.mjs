/* The one question of the wizard in the step graph: the VPN branch, the other two paths, the pressed tile. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { navKind, settleStep, stripSteps, tunnelBranch, whatOf, wizardPath } from "./wizard-steps.ts";

const ctx = (over = {}) => ({ hasNet: true, inApp: false, proxyOn: true, scope: "system", os: "mac", skipped: false, router: false, ...over });
const base = { tunnel: true, os: "windows", scope: "system", mode: "tunnel" };

describe("tunnelBranch", () => {
  it("true only for a tunnel block, the system scope and mode tunnel", () => {
    assert.equal(tunnelBranch(ctx(base)), true);
    assert.equal(tunnelBranch(ctx({ ...base, os: "mac" })), true, "the system is not looked at");
    assert.equal(tunnelBranch(ctx({ ...base, tunnel: false })), false);
    assert.equal(tunnelBranch(ctx({ ...base, scope: "browser" })), false);
    assert.equal(tunnelBranch(ctx({ ...base, mode: "proxy" })), false);
    assert.equal(tunnelBranch(ctx({ ...base, mode: null })), false);
  });

  it("mode tunnel without a tunnel block gives the proxy path", () => {
    assert.deepEqual(wizardPath(ctx({ ...base, tunnel: false })), ["join", "exit", "scope", "os", "strict", "guide"]);
  });
});

describe("the three paths", () => {
  it("browser, proxy and VPN", () => {
    assert.deepEqual(wizardPath(ctx({ scope: "browser" })), ["join", "exit", "scope", "browser", "strict", "guide"]);
    assert.deepEqual(wizardPath(ctx({ ...base, mode: "proxy" })), ["join", "exit", "scope", "os", "strict", "guide"]);
    assert.deepEqual(wizardPath(ctx(base)), ["join", "exit", "scope", "mode", "on"]);
  });

  it("a phone has no strict step, in the browser and the proxy path alike", () => {
    assert.deepEqual(wizardPath(ctx({ scope: "browser", os: "android" })), ["join", "exit", "scope", "guide"]);
    assert.deepEqual(wizardPath(ctx({ os: "ios" })), ["join", "exit", "scope", "os", "guide"]);
  });

  it("the VPN step is the last one: Finish, and the cursor settles on it", () => {
    assert.equal(navKind(ctx(base), "on"), "finish");
    assert.equal(settleStep(ctx(base), "mode"), "on");
    assert.equal(settleStep(ctx({ ...base, vpnOn: true }), "mode"), "on", "a running network leaves the cursor on the last step");
  });

  it("the Turn on strip step is not done while the network is off or starting, done once it runs", () => {
    const state = (c) => stripSteps(ctx(c), "on", new Set()).at(-1).state;
    assert.equal(state({ ...base, vpnOn: false }), "current");
    assert.equal(state({ ...base, vpnOn: true }), "done");
    assert.equal(stripSteps(ctx({ ...base, vpnOn: false }), "on", new Set()).at(-1).id, "on");
  });

  it("the proxy and browser paths have no Turn on step", () => {
    assert.ok(!wizardPath(ctx({ scope: "browser" })).includes("on"));
    assert.ok(!wizardPath(ctx({ ...base, mode: "proxy" })).includes("on"));
  });
});

describe("whatOf", () => {
  it("names the pressed tile", () => {
    assert.equal(whatOf(ctx({ scope: "browser" })), "browser");
    assert.equal(whatOf(ctx({ mode: "proxy" })), "proxy");
    assert.equal(whatOf(ctx({ mode: null })), "proxy");
    assert.equal(whatOf(ctx(base)), "tunnel");
    assert.equal(whatOf(ctx({ ...base, tunnel: false })), "proxy");
  });
});
