/* Remote-control arrows on the exit radios (TV page only). In Chromium an arrow inside a radio group picks the
 * neighbour radio. On a TV that would change the exit while the focus only passes. So the arrow moves the focus
 * to the nearest focusable element in its direction, and only OK/Enter (a click) picks. */

import { inTvPage } from "./browser-setup.ts";

export type TvDirection = "left" | "right" | "up" | "down";
export interface TvRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const ARROWS: Record<string, TvDirection> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
const FOCUSABLE = 'a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"])';
/** A cross-axis miss counts double: the next item in the same row or column wins. */
const CROSS_WEIGHT = 2;

const centre = (r: TvRect): { x: number; y: number } => ({ x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });

/** The step from `from` to `to` as `[along the arrow, across it]`; `along` is positive when `to` lies ahead. */
function steps(from: TvRect, to: TvRect, dir: TvDirection): [number, number] {
  const a = centre(from);
  const b = centre(to);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  if (dir === "right") return [dx, Math.abs(dy)];
  if (dir === "left") return [-dx, Math.abs(dy)];
  return dir === "down" ? [dy, Math.abs(dx)] : [-dy, Math.abs(dx)];
}

/** The index of the nearest rectangle in the direction, or `null` when none lies ahead. */
export function nearestInDirection(from: TvRect, others: TvRect[], dir: TvDirection): number | null {
  let best: number | null = null;
  let bestScore = Infinity;
  others.forEach((rect, i) => {
    const [along, across] = steps(from, rect, dir);
    const score = along + CROSS_WEIGHT * across;
    if (along > 0 && score < bestScore) {
      best = i;
      bestScore = score;
    }
  });
  return best;
}

function visibleTargets(self: HTMLElement): HTMLElement[] {
  const all = Array.from(document.querySelectorAll<HTMLElement>(FOCUSABLE));
  return all.filter((el) => el !== self && !(el as HTMLInputElement).disabled && el.getClientRects().length > 0);
}

/** `keydown` handler for the exit radios: on a TV an arrow moves the focus and does not pick. */
export function onTvArrow(event: KeyboardEvent): void {
  const dir = ARROWS[event.key];
  if (!dir || !inTvPage()) return;
  event.preventDefault();
  const self = event.target as HTMLElement;
  const targets = visibleTargets(self);
  const at = nearestInDirection(self.getBoundingClientRect(), targets.map((el) => el.getBoundingClientRect()), dir);
  if (at !== null) targets[at].focus();
}
