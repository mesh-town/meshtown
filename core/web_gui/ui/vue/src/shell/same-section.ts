/* A click on a link to the section that is already open. The desktop window asks the tray about each load,
 * and it reads such a click as a reload: the page would lose the edits that are not saved. */

/** Stops a plain click on a link whose `href` is the current `hash`. A click with a modifier key or with
 * another button keeps the usual action of the browser. */
export function stayOnOpenSection(ev: Event, hash: string): void {
  const click = ev as MouseEvent;
  if (click.button !== 0 || click.ctrlKey || click.metaKey || click.shiftKey) return;
  const link = click.target instanceof Element ? click.target.closest("a[href]") : null;
  if (link && link.getAttribute("href") === hash) click.preventDefault();
}
