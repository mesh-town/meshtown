/* The groups of the exit list by country and the "Any in …" tile. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { countryGroups } from "./exit-countries.ts";

const row = (idFull, country, over = {}) => ({ idFull, label: idFull, country, online: true, active: false, path: null, rttMs: null, checked: false, ...over });
const titles = (groups) => groups.map((g) => g.title);
const ids = (group) => group.items.map((i) => i.idFull);

describe("countryGroups", () => {
  it("orders the countries by their English name and keeps the member order", () => {
    const groups = countryGroups([row("a", "SE"), row("b", "de"), row("c", "SE")], null);
    assert.deepEqual(titles(groups), ["Germany", "Sweden"]);
    assert.deepEqual(ids(groups[1]), ["a", "c"]);
  });

  it("puts the members without a country last", () => {
    const groups = countryGroups([row("a", null), row("b", "SE"), row("c", "SE")], null);
    assert.deepEqual(titles(groups), ["Sweden", "Country unknown"]);
    assert.deepEqual(ids(groups[1]), ["a"]);
    assert.equal(groups[1].any, null);
  });

  it("makes one group without a title when no member has a country", () => {
    const groups = countryGroups([row("a", null), row("b", null)], null);
    assert.deepEqual(titles(groups), [null]);
    assert.equal(groups[0].any, null);
  });

  it("keeps one group in its own order when each country has one member", () => {
    const groups = countryGroups([row("a", "SE"), row("b", null), row("c", "de")], null);
    assert.deepEqual(titles(groups), [null]);
    assert.deepEqual(ids(groups[0]), ["a", "b", "c"]);
  });

  it("offers Any for two members and counts the usable ones", () => {
    const [group] = countryGroups([row("a", "SE"), row("b", "SE", { online: false }), row("c", "SE", { blocked: true })], null);
    assert.deepEqual(group.any, { code: "SE", online: 1, total: 3, via: null });
  });

  it("offers no Any for one member, but does for the chosen country", () => {
    assert.equal(countryGroups([row("a", "SE"), row("b", "de"), row("c", "de")], null)[1].any, null);
    const [group] = countryGroups([row("a", "SE", { active: true })], "SE");
    assert.deepEqual(group.any, { code: "SE", online: 1, total: 1, via: "a" });
  });

  it("keeps the chosen country that has no members", () => {
    const groups = countryGroups([row("a", "DE")], "SE");
    assert.deepEqual(titles(groups), ["Germany", "Sweden"]);
    assert.deepEqual(groups[1].any, { code: "SE", online: 0, total: 0, via: null });
  });
});
