/* The state panel speaks of the VPN when it is on (`home-view.ts`, `ctx.vpn`): which apps open sites via the exit. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { EXIT_DOWN_TAIL, EXIT_DOWN_TAIL_STRICT, ROUTE_VPN_NO_EXIT_TEXT } from "../common/words.ts";
import { HOME_VPN_OFF_MAIN, HOME_VPN_OFF_MAIN_PROXY } from "./home-card-texts.ts";
import { panelCoversVpn, statePanel } from "./home-view.ts";

const SELF = { self: true, online: true, id: "aaaa1111", id_full: "A".repeat(64), name: "me" };
const PEER = { id: "bbbb2222", id_full: "B".repeat(64), name: "peer-one", online: true, exit: true };
const EXIT = { id: "bbbb2222", id_full: "B".repeat(64), name: "peer-one", active: true };
const snap = (route, over = {}) => ({ node: { status: "online" }, network: { label: "home" }, peers: [SELF, PEER], route, ...over });
const via = () => snap({ state: "exit", exits: [EXIT] });
const ctx = (vpn, over = {}) => ({ multi: false, netOf: () => null, vpn, ...over });

describe("statePanel with the VPN on", () => {
  it("all apps and an exit: \"All apps connect through X\"", () => {
    assert.equal(statePanel(via(), null, null, ctx("all")).main, "All apps connect through peer-one");
  });

  it("selected apps and an exit: \"The chosen apps connect through X\"", () => {
    assert.equal(statePanel(via(), null, null, ctx("selected")).main, "The chosen apps connect through peer-one");
  });

  it("no exit: the VPN is on, apps connect directly", () => {
    const p = statePanel(snap({ state: "direct", exits: [] }), null, null, ctx("all"));
    assert.equal(p.main, ROUTE_VPN_NO_EXIT_TEXT);
  });

  it("the header line stays as it was", () => {
    assert.equal(statePanel(via(), null, null, ctx("all")).line, "Sites open through peer-one");
  });

  it("no VPN: the texts are the old ones", () => {
    for (const vpn of [null, undefined]) {
      assert.equal(statePanel(via(), null, null, ctx(vpn)).main, "In the browser, sites open through peer-one");
      assert.equal(statePanel(snap({ state: "direct", exits: [] }), null, null, ctx(vpn)).main, "In the browser, sites open directly");
    }
  });

  it("several networks: the texts do not change", () => {
    const multi = ctx("all", { multi: true, netOf: () => "work" });
    const p = statePanel(via(), null, null, multi);
    assert.ok(!p.main.includes("All apps"), p.main);
  });
});

describe("statePanel: the exit is not reachable", () => {
  const down = (socks) => snap({ state: "unavailable", exits: [{ ...EXIT, active: false }] }, { socks });

  it("strict: the tail says sites don't open", () => {
    assert.ok(statePanel(down({ strict: true }), null, null, ctx(null)).main.endsWith(EXIT_DOWN_TAIL_STRICT));
  });

  it("not strict: the old tail", () => {
    assert.ok(statePanel(down({ strict: false }), null, null, ctx(null)).main.endsWith(EXIT_DOWN_TAIL));
    assert.ok(statePanel(down(undefined), null, null, ctx(null)).main.endsWith(EXIT_DOWN_TAIL));
  });
});

describe("panelCoversVpn", () => {
  it("true for the turn-on action or the turning-on spinner, false otherwise", () => {
    assert.equal(panelCoversVpn({ level: "orange", main: "x", sub: "", actions: ["vpn-on"] }), true);
    assert.equal(panelCoversVpn({ level: "orange", main: "Turning on the virtual network…", sub: "", actions: [], busy: true }), true);
    assert.equal(panelCoversVpn({ level: "grey", main: "Joining", sub: "", actions: [], busy: true }), false);
    assert.equal(panelCoversVpn({ level: "green", main: "x", sub: "", actions: ["pick-other"] }), false);
  });
});

describe("statePanel with the VPN tile chosen and the VPN off", () => {
  const off = (socks) => statePanel(snap({ state: "direct", exits: [] }, { socks, tunnel: { enabled: false, status: "off", iface: null, error: null } }), null, null, ctx(null, { vpnWanted: true }));

  it("vpn-off panel with the proxy on names the proxy", () => {
    const p = off({ enabled: true, listen: "127.0.0.1:1080" });
    assert.equal(p.main, HOME_VPN_OFF_MAIN_PROXY);
    assert.equal(p.line, HOME_VPN_OFF_MAIN_PROXY);
  });

  it("vpn-off panel with the proxy off keeps the direct text", () => {
    const p = off({ enabled: false, listen: "" });
    assert.equal(p.main, HOME_VPN_OFF_MAIN);
    assert.equal(p.line, HOME_VPN_OFF_MAIN);
  });
});
