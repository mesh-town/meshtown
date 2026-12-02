/* The scroll target of the wizard (`scroll-target.ts`): the card top when it fits with the new row, else the row. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { scrollTarget } from "./scroll-target.ts";

describe("scrollTarget", () => {
  it("the card fits → scroll to the card", () => {
    assert.equal(scrollTarget(-200, 500, 768), "card");
    assert.equal(scrollTarget(100, 868, 768), "card");
  });
  it("the row is below the window → scroll to the row", () => {
    assert.equal(scrollTarget(0, 900, 768), "row");
    assert.equal(scrollTarget(-300, 700, 768), "row");
  });
  it("no card → scroll to the row", () => {
    assert.equal(scrollTarget(null, 300, 768), "row");
  });
});
