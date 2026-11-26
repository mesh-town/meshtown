// The list of apps for the tunnel: what a typed name or a picked file turns into, and the `tunnel.apps` write.
// The mode ("all" or "selected") is saved next to the list, so "All apps" keeps the names.

import { fieldErrorText, saveConfigFields } from "../core/save-config.ts";
import type { Store } from "../core/store.ts";

/** The name to keep: trimmed; a pasted quoted path loses its quotes. Empty text gives "". */
export function appName(raw: string): string {
  return raw.trim().replace(/^"(.*)"$/, "$1").trim();
}

/** Adds a name unless it is empty or already there (Windows names do not care about case). */
export function withApp(list: string[], raw: string): string[] {
  const name = appName(raw);
  const known = list.some((a) => a.toLowerCase() === name.toLowerCase());
  return name && !known ? [...list, name] : list;
}

/** Saves the mode and, for "selected", the list; "all" leaves the saved list alone. Returns an error text, or "" when the node took the write. */
export async function saveApps(store: Store, all: boolean, apps: string[]): Promise<string> {
  const changes = all ? { "tunnel.apps_mode": "all" } : { "tunnel.apps": apps, "tunnel.apps_mode": "selected" };
  const res = await saveConfigFields(store, changes);
  return res.ok ? "" : fieldErrorText(res.error, changes);
}
