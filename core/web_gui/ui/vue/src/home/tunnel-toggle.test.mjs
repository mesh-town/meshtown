/* The tunnel view (`tunnel-toggle.ts`): what the switch shows for the node's `tunnel` block. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { tunnelView } from "./tunnel-toggle.ts";

const state = (over) => ({ tunnel: { enabled: true, status: "on", iface: "utun4", error: null, ...over } });

describe("tunnelView", () => {
  it("starting_disables_switch", () => {
    const v = tunnelView(state({ status: "starting", iface: null }));
    assert.equal(v.disabled, true);
    assert.equal(v.label, "Turning on… If Windows asks, allow the change.");
  });

  it("needs_repair_shows_banner", () => {
    const v = tunnelView(state({ enabled: false, status: "needs_repair", iface: null }));
    assert.equal(v.repair, true);
    assert.equal(v.checked, false);
  });

  it("no_tunnel_block_hides_switch", () => {
    assert.equal(tunnelView({}), null);
    assert.equal(tunnelView(null), null);
  });

  it("given on, then the switch is on and the label names the interface", () => {
    const v = tunnelView(state({}));
    assert.equal(v.checked, true);
    assert.equal(v.disabled, false);
    assert.match(v.label, /^On · all apps go through .*\(utun4\)$/);
  });

  it("on_with_apps_says_chosen_apps", () => {
    const v = tunnelView(state({}), ["notepad.exe"]);
    assert.match(v.label, /^On · the chosen apps go through .*\(utun4\)$/);
    assert.equal(tunnelView(state({ iface: null }), ["a.exe"]).label.startsWith("On · the chosen apps go through"), true);
  });

  it("on_without_apps_says_all_apps", () => {
    assert.match(tunnelView(state({}), []).label, /^On · all apps go through .*\(utun4\)$/);
    assert.match(tunnelView(state({}), null).label, /^On · all apps go through /);
  });

  it("given an error, then the switch is off and the reason is shown", () => {
    const v = tunnelView(state({ status: "error", iface: null, error: "denied" }));
    assert.equal(v.checked, false);
    assert.equal(v.failed, true);
    assert.equal(v.label, "Couldn't turn on: denied");
  });
});
