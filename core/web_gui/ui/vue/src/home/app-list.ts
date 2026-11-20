// The list of apps for the tunnel: what a typed name or a picked file turns into, and the `tunnel.apps` write.
// "All apps" is an empty list in the config.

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

/** Saves `tunnel.apps`; returns an error text, or "" when the node took the write. */
export async function saveApps(store: Store, apps: string[]): Promise<string> {
  const changes = { "tunnel.apps": apps };
  const res = await saveConfigFields(store, changes);
  return res.ok ? "" : fieldErrorText(res.error, changes);
}
