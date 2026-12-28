/* A chosen country without an online exit: the panel, Diagnostics and "Site checks" say so. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { statePanel } from "./home-view.ts";
import { diagnosticChecks } from "../diagnostics/diag-checks.ts";
import { siteSummary, viaHead, exitPath } from "../domains/domains-summary.ts";
import { siteNets } from "../domains/domains-view.ts";
import { netsStore } from "../testing/nets-store.mjs";
import { routeLine } from "./route-line.ts";

const AA = "A1".repeat(32);
const BB = "B1".repeat(32);
const TEXT = "No exit in Sweden is online — sites don't open";

const down = { state: "unavailable", country: "SE", exits: [] };

function downStore(strict = true) {
  const store = netsStore([{ id: "main", label: "a", offers: [AA], exits: [], proxy: true }]);
  Object.assign(store.state, { route: down, socks: { enabled: true, listen: "127.0.0.1:1080", strict } });
  return store;
}

describe("no exit of the chosen country is online", () => {
  it("the panel says so, with the tail of the strict choice", () => {
    assert.equal(statePanel(downStore().state).main, TEXT);
    assert.match(statePanel(downStore(false).state).main, /^No exit in Sweden is online — sites open directly/);
  });

  it("Diagnostics says so", () => {
    assert.equal(diagnosticChecks(downStore().state).find((r) => r.key === "exit").text, TEXT);
  });

  it("Site checks say so, not \"no exit chosen\"", () => {
    const nets = siteNets(downStore());
    assert.equal(viaHead(exitPath(nets, "main", [])).sub, TEXT);
    const sum = siteSummary({ name: "a.org", checking: false, byNet: {} }, nets, "main", []);
    assert.equal(sum.kind, "exit-offline");
    assert.equal(sum.note, TEXT);
  });

  it("the header line of another town says so", () => {
    const store = netsStore([{ id: "main", label: "a", offers: [AA], exits: [], proxy: false }, { id: "k7q2xa", label: "b", offers: [BB], exits: [], proxy: true }]);
    Object.assign(store.slots.k7q2xa.state, { route: down, socks: { strict: true } });
    assert.equal(routeLine(store).text, TEXT);
  });

  it("the header line of another town names the member that the country picked", () => {
    const store = netsStore([{ id: "main", label: "a", offers: [AA], exits: [], proxy: false }, { id: "k7q2xa", label: "b", offers: [BB], exits: [], proxy: true }]);
    const state = store.slots.k7q2xa.state;
    state.route = { state: "exit", country: "SE", exits: [{ ...state.peers[1], active: true, by_country: true }] };
    assert.equal(routeLine(store).text, "Sites open through exit-b (b)");
  });
});
