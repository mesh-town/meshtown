/** What the wizard scrolls into view after a step change: the top of the card, or the row of the new step. */
export type ScrollTarget = "card" | "row";

/**
 * The card top wins when the span from the card top to the row bottom fits in the window, so the heading
 * and the new step show together. Without a card, or when the span is too tall, the row wins.
 * The numbers are viewport coordinates (`getBoundingClientRect`).
 */
export function scrollTarget(cardTop: number | null, rowBottom: number, viewHeight: number): ScrollTarget {
  if (cardTop === null) return "row";
  return rowBottom - cardTop <= viewHeight ? "card" : "row";
}
