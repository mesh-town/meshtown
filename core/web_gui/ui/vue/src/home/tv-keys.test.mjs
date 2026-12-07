/* TV arrows: the nearest neighbour in the direction of the arrow, on a grid of 3 columns and 2 rows. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { nearestInDirection } from "./tv-keys.ts";

const rect = (col, row) => ({ left: col * 100, top: row * 50, right: col * 100 + 90, bottom: row * 50 + 40 });
const CELLS = [[0, 0], [1, 0], [2, 0], [0, 1], [1, 1], [2, 1]].map(([c, r]) => rect(c, r));
const from = (i) => CELLS[i];
const others = (i) => CELLS.filter((_, k) => k !== i);
/** The index in the full grid of the neighbour found from cell `i`. */
function go(i, dir) {
  const found = nearestInDirection(from(i), others(i), dir);
  return found === null ? null : CELLS.indexOf(others(i)[found]);
}

describe("nearestInDirection (grid 3x2)", () => {
  it("right: the next cell of the row", () => assert.equal(go(0, "right"), 1));
  it("down: the cell below", () => assert.equal(go(1, "down"), 4));
  it("left: the previous cell of the row", () => assert.equal(go(2, "left"), 1));
  it("up: the cell above", () => assert.equal(go(5, "up"), 2));
  it("returns null at the edge", () => {
    assert.equal(go(2, "right"), null);
    assert.equal(go(0, "left"), null);
    assert.equal(go(0, "up"), null);
    assert.equal(go(4, "down"), null);
  });
});

describe("nearestInDirection (wide tile above a row)", () => {
  const wide = { left: 0, top: 0, right: 301, bottom: 40 };
  const row = [0, 1, 2].map((c) => ({ left: c * 100, top: 60, right: c * 100 + 90, bottom: 100 }));
  // The centre of the wide tile is 150.5, the centre of the middle tile is 145.
  it("right from the middle tile: the right tile", () => {
    assert.equal(nearestInDirection(row[1], [wide, row[0], row[2]], "right"), 2);
  });
  it("up from the middle tile: the wide tile", () => {
    assert.equal(nearestInDirection(row[1], [wide, row[0], row[2]], "up"), 0);
  });
  it("down from the wide tile: a tile of the row", () => {
    assert.notEqual(nearestInDirection(wide, row, "down"), null);
  });
});

describe("nearestInDirection (overlap)", () => {
  it("an element overlapping along the arrow axis is not ahead", () => {
    const self = { left: 0, top: 0, right: 100, bottom: 40 };
    const over = { left: 50, top: 100, right: 250, bottom: 140 };
    assert.equal(nearestInDirection(self, [over], "right"), null);
    assert.equal(nearestInDirection(self, [{ left: 50, top: 20, right: 150, bottom: 60 }], "down"), null);
  });
});
