/* The chosen country and the member that it picks: neither counts as a chosen exit. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { chosenCountry, chosenExitIds, pickChosenCountry } from "./exits.ts";
import { netsStore } from "../testing/nets-store.mjs";

const AA = "A1".repeat(32);
const BB = "B1".repeat(32);

const entry = (full, byCountry) => ({ id_full: full, by_country: byCountry });
const state = (exits, country = null, rev = 1) => ({ config_rev: rev, route: { exits, country } });
const store = (snapshot, config, configRev) => ({ lead: "main", state: snapshot, config, configRev, slots: {} });

describe("by_country is not a chosen exit", () => {
  it("leaves the member that the country picked out of the snapshot list", () => {
    const s = store(state([entry(AA, false), entry(BB, true)], "SE"), null, null);
    assert.deepEqual(chosenExitIds(s), [AA]);
  });
});

describe("pickChosenCountry", () => {
  it("takes the page config when it is not older than the snapshot", () => {
    assert.equal(pickChosenCountry(state([], "DE", 2), "SE", 2), "SE");
  });

  it("takes the snapshot when it is newer than the config", () => {
    assert.equal(pickChosenCountry(state([], "DE", 3), "SE", 2), "DE");
  });

  it("takes the snapshot without a config revision, and the config without a snapshot", () => {
    assert.equal(pickChosenCountry(state([], "DE"), "SE", null), "DE");
    assert.equal(pickChosenCountry(null, "SE", null), "SE");
  });
});

describe("chosenCountry", () => {
  it("reads the config of the leading town", () => {
    const s = store(state([], null), { route: { exits: [], country: "SE" } }, 1);
    assert.equal(chosenCountry(s, "main"), "SE");
  });

  it("reads the snapshot of another town", () => {
    const s = netsStore([{ id: "main", label: "a", offers: [AA], exits: [], proxy: false }, { id: "k7q2xa", label: "b", offers: [BB], exits: [], proxy: true }]);
    s.slots.k7q2xa.state.route.country = "SE";
    assert.equal(chosenCountry(s, "k7q2xa"), "SE");
  });
});
