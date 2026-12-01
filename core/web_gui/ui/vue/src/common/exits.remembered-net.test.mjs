/* Reading the remembered exits per network: a main entry belongs to `main`, an entry of another network never leaks into it. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { REMEMBERED_KEY, getRememberedFor, setRememberedFor } from "./exits.ts";

const storageOf = (value) => ({ getItem: (k) => (k === REMEMBERED_KEY ? JSON.stringify(value) : null), setItem: () => {} });

describe("remembered exits per network", () => {
  it("a main entry is the memory of main only", () => {
    const st = storageOf([{ id: "old-id", slot: "main" }]);
    assert.deepEqual(getRememberedFor("main", st), ["old-id"]);
    assert.deepEqual(getRememberedFor("k7q2xa", st), []);
  });

  it("an entry of another network is not in main", () => {
    const st = storageOf([{ id: "x", slot: "k7q2xa" }]);
    assert.deepEqual(getRememberedFor("main", st), []);
    assert.deepEqual(getRememberedFor("k7q2xa", st), ["x"]);
  });

  it("main entries are written as objects and read back; a bare string is not read", () => {
    const data = {};
    const st = { getItem: (k) => data[k] ?? null, setItem: (k, v) => { data[k] = v; } };
    setRememberedFor("main", ["a"], st);
    assert.equal(data[REMEMBERED_KEY], '[{"id":"a","slot":"main"}]');
    assert.deepEqual(getRememberedFor("main", st), ["a"]);
    assert.deepEqual(getRememberedFor("main", storageOf(["old"])), []);
  });
});
