/* The "+" tile of "Your towns" takes its size from CSS (a bound `style` breaks the CSP). It must be as large as the rings beside it. */

import { it } from "vitest";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { RING } from "./ring-config.ts";

const css = readFileSync(new URL("../../../../css/20-home.css", import.meta.url), "utf8");

// The sizes of the tile in the order of the file: wide first, then the narrow window.
const sizes = [...css.matchAll(/\.home-net-plus\{width:(\d+)px;height:(\d+)px;/g)].map((m) => [Number(m[1]), Number(m[2])]);

it("the + tile is as large as a ring in a wide and in a narrow window", () => {
  assert.deepEqual(sizes, [
    [RING.sizeWidePx, RING.sizeWidePx],
    [RING.sizeNarrowPx, RING.sizeNarrowPx],
  ]);
});
