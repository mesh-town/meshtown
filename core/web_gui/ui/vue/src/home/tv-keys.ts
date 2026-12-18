/* Remote-control keys on the exit tiles (TV page only). The tile takes the focus (its radio is invisible), an arrow
 * moves the focus to the nearest focusable element in its direction, and only OK/Enter/Space picks. */

import { inTvPage } from "./browser/browser-setup.ts";

export type TvDirection = "left" | "right" | "up" | "down";
export interface TvRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const ARROWS: Record<string, TvDirection> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
const FOCUSABLE = 'a[href], button, input:not([tabindex="-1"]), select, textarea, [tabindex]:not([tabindex="-1"])';
/** A cross-axis miss counts double: the next item in the same row or column wins. */
const CROSS_WEIGHT = 2;

const centre = (r: TvRect): { x: number; y: number } => ({ x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });

/** The step from `from` to `to` as `[gap along the arrow, miss across it]`; the gap is `null` unless `to` lies ahead,
 * that is, its near edge is not closer than the far edge of `from` (one pixel of slack). */
function steps(from: TvRect, to: TvRect, dir: TvDirection): [number | null, number] {
  const a = centre(from);
  const b = centre(to);
  const gap = (g: number): number | null => (g >= -1 ? Math.max(0, g) : null);
  if (dir === "right") return [gap(to.left - from.right), Math.abs(b.y - a.y)];
  if (dir === "left") return [gap(from.left - to.right), Math.abs(b.y - a.y)];
  if (dir === "down") return [gap(to.top - from.bottom), Math.abs(b.x - a.x)];
  return [gap(from.top - to.bottom), Math.abs(b.x - a.x)];
}

/** The index of the nearest rectangle in the direction, or `null` when none lies ahead. */
export function nearestInDirection(from: TvRect, others: TvRect[], dir: TvDirection): number | null {
  let best: number | null = null;
  let bestScore = Infinity;
  others.forEach((rect, i) => {
    const [along, across] = steps(from, rect, dir);
    if (along === null) return;
    const score = along + CROSS_WEIGHT * across;
    if (score < bestScore) {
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

/** On a TV an arrow moves the focus and does not pick. */
export function onTvArrow(event: KeyboardEvent): void {
  const dir = ARROWS[event.key];
  if (!dir || !inTvPage()) return;
  event.preventDefault();
  const self = event.target as HTMLElement;
  const targets = visibleTargets(self);
  const at = nearestInDirection(self.getBoundingClientRect(), targets.map((el) => el.getBoundingClientRect()), dir);
  if (at !== null) targets[at].focus();
}

/** `keydown` handler for an exit tile: arrows move the focus; Enter and Space click the tile's radio. */
export function onTvTileKey(event: KeyboardEvent): void {
  if (!inTvPage()) return;
  if (ARROWS[event.key]) return onTvArrow(event);
  const tile = event.currentTarget as HTMLElement;
  if (event.target !== tile || (event.key !== "Enter" && event.key !== " ")) return;
  event.preventDefault();
  const radio = tile.querySelector<HTMLInputElement>("input");
  if (radio && !radio.disabled) radio.click();
}
