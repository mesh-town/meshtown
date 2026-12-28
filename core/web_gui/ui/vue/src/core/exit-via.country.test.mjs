/* The PUT bodies of the exit choice with countries: a country, a member, "Directly", in both towns. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { exitChoiceValue, saveDirect, saveExitIn } from "./exit-via.ts";
import { countryChoice } from "../home/exit/exit-list.ts";
import { netsStore } from "../testing/nets-store.mjs";

const AA = "A1".repeat(32);
const BB = "B1".repeat(32);
const SECOND = "k7q2xa";
const SE = countryChoice("SE");

// `countries`: the chosen country by town; `proxy`: the town of the proxy.
function setup({ proxy = "main", exits = {}, countries = {} } = {}) {
  const town = (id, offer) => ({ id, label: id, offers: [offer], exits: exits[id] ?? [], proxy: proxy === id });
  const store = netsStore([town("main", AA), town(SECOND, BB)]);
  for (const [id, country] of Object.entries(countries)) {
    store.slots[id].state.route.country = country;
    const config = id === "main" ? store.config : store.slots[id].config;
    config.route.country = country;
  }
  const calls = [];
  const api = async (method, path, body) => {
    calls.push({ method, path, config: body?.config });
    return { rev: 2, config: body?.config };
  };
  const deps = { api, remember: () => {} };
  const puts = () => calls.filter((c) => c.method === "PUT").map((c) => [c.path, c.config.route, c.config.proxy?.net]);
  return { store, deps, puts };
}

const route = (exits, country) => ({ exits, country });

describe("the PUT of a choice", () => {
  it("a country in the primary town", async () => {
    const w = setup({ exits: { main: [AA] } });
    await saveExitIn(w.store, "main", SE, w.deps);
    assert.deepEqual(w.puts(), [["/api/config", route([], "SE"), undefined]]);
  });

  it("a member clears the country", async () => {
    const w = setup({ countries: { main: "SE" } });
    await saveExitIn(w.store, "main", AA, w.deps);
    assert.deepEqual(w.puts(), [["/api/config", route([AA], null), undefined]]);
  });

  it("Directly clears both", async () => {
    const w = setup({ countries: { main: "SE" } });
    await saveDirect(w.store, w.deps);
    assert.deepEqual(w.puts(), [["/api/config", route([], null), undefined]]);
  });

  it("a country in another town", async () => {
    const w = setup();
    await saveExitIn(w.store, SECOND, SE, w.deps);
    assert.deepEqual(w.puts(), [[`/api/net/${SECOND}/config`, route([], "SE"), undefined]]);
  });

  it("a member in another town", async () => {
    const w = setup({ countries: { [SECOND]: "SE" }, proxy: SECOND });
    await saveExitIn(w.store, SECOND, BB, w.deps);
    assert.deepEqual(w.puts(), [[`/api/net/${SECOND}/config`, route([BB], null), undefined]]);
  });
});

describe("the proxy move", () => {
  it("writes only proxy.net for the country that the town has", async () => {
    const w = setup({ countries: { [SECOND]: "SE" } });
    await saveExitIn(w.store, SECOND, SE, w.deps);
    assert.deepEqual(w.puts().map((p) => [p[0], p[2]]), [["/api/config", SECOND]]);
  });

  it("writes the fields and proxy.net for a member when the town has a country and lists it", async () => {
    const w = setup({ exits: { [SECOND]: [BB] }, countries: { [SECOND]: "SE" } });
    await saveExitIn(w.store, SECOND, BB, w.deps);
    assert.deepEqual(w.puts().map((p) => p[0]), [`/api/net/${SECOND}/config`, "/api/config"]);
    assert.deepEqual(w.puts()[0][1], route([BB], null));
    assert.equal(w.puts()[1][2], SECOND);
  });

  it("writes one PUT when the primary town takes the proxy back", async () => {
    const w = setup({ proxy: SECOND, countries: { main: "SE" } });
    await saveExitIn(w.store, "main", SE, w.deps);
    assert.deepEqual(w.puts().map((p) => [p[0], p[2]]), [["/api/config", "main"]]);
  });
});

describe("exitChoiceValue with a country", () => {
  it("names the town of the proxy and the country", () => {
    const w = setup({ proxy: SECOND, countries: { [SECOND]: "SE" } });
    assert.equal(exitChoiceValue(w.store), `${SECOND}|country:SE`);
  });

  it("prefers the country over a chosen member", () => {
    const w = setup({ exits: { main: [AA] }, countries: { main: "SE" } });
    assert.equal(exitChoiceValue(w.store), "main|country:SE");
  });

  it("ignores the member that the country picked", () => {
    const w = setup({ exits: { main: [AA] } });
    w.store.state.route.exits[0].by_country = true;
    w.store.config.route.exits = [];
    assert.equal(exitChoiceValue(w.store), "");
  });
});
