/* Home texts that depend on the state: the member count of a town, an exit that stopped offering, the proxy-off panel,
 * the strict pair of the exit-offline texts, the join failure text in the app. */

import { afterEach, describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { netRowView, statePanel } from "./home-view.ts";
import { netsExitNoNetText, netsExitNotOfferedText, netsExitOfflineText } from "./nets-texts.ts";
import { HOME_PROXY_OFF_PANEL } from "./home-flow-texts.ts";

const SELF = { self: true, online: true, id: "aaaa1111", id_full: "A".repeat(64), name: "me" };
const PEER = { id: "bbbb2222", id_full: "B".repeat(64), name: "peer-one", online: true, exit: true };
const SOCKS = { enabled: true, listen: "127.0.0.1:1080" };
const snap = (route, over = {}) => ({ node: { status: "online" }, network: { label: "home" }, peers: [SELF, PEER], route, socks: SOCKS, ...over });
const brief = (online, total) => ({ id: "main", peers_online: online, peers_total: total, members_admitting: 0 });
const slot = { state: {} };

afterEach(() => vi.unstubAllGlobals());

describe("netRowView summary uses the wording of the Towns tab", () => {
  it("0 of 3 others online: \"you and 3 others, 0 online\"", () => {
    assert.equal(netRowView(brief(0, 3), slot).summary, "you and 3 others, 0 online");
  });
  it("2 of 3 others online", () => assert.equal(netRowView(brief(2, 3), slot).summary, "you and 3 others, 2 online"));
  it("nobody else: \"only you\"", () => assert.equal(netRowView(brief(0, 0), slot).summary, "only you"));
  it("no state of the town: \"no connection\"", () => assert.equal(netRowView(brief(2, 3), undefined).summary, "no connection"));
});

describe("exit that is online but no longer an exit", () => {
  const down = (exit, online = true) => snap({ state: "unavailable", exits: [{ id: PEER.id, id_full: PEER.id_full, name: "peer-one", online, exit }] });
  it("says \"no longer offers an exit\", not \"offline\"", () => {
    assert.ok(statePanel(down(false)).main.startsWith("peer-one no longer offers an exit — "));
  });
  it("an offline member stays \"is offline\"", () => {
    assert.ok(statePanel(down(null, false)).main.startsWith("peer-one is offline — "));
  });
});

describe("proxy is off", () => {
  it("direct route: the panel says the browser opens sites without the program", () => {
    assert.equal(statePanel(snap({ state: "direct", exits: [] }, { socks: { enabled: false } })).main, HOME_PROXY_OFF_PANEL);
  });
  it("exit route: the same phrase", () => {
    const state = snap({ state: "exit", exits: [{ id: PEER.id, id_full: PEER.id_full, name: "peer-one", active: true }] }, { socks: { enabled: false } });
    assert.equal(statePanel(state).main, HOME_PROXY_OFF_PANEL);
  });
  it("the proxy is on: the usual phrase", () => {
    assert.notEqual(statePanel(snap({ state: "direct", exits: [] })).main, HOME_PROXY_OFF_PANEL);
  });
});

describe("strict pair of the multi-town texts", () => {
  it("offline exit, strict is off: sites open directly", () => {
    assert.equal(netsExitOfflineText("p", "n", false), "p (n) is offline — sites open directly and see where you really are.");
  });
  it("offline exit, strict is on: sites don't open", () => {
    assert.equal(netsExitOfflineText("p", "n", true), "p (n) is offline — sites don't open until it's back.");
  });
  it("no longer offers: sites open directly, or won't open when strict", () => {
    assert.ok(netsExitNotOfferedText("p", false).includes("so sites open directly."));
    assert.ok(netsExitNotOfferedText("p", true).includes("so sites won't open."));
  });
  it("no network of the exit", () => {
    assert.ok(netsExitNoNetText(false).startsWith("Sites open directly: "));
    assert.ok(netsExitNoNetText(true).startsWith("Sites won't open: "));
  });
});
