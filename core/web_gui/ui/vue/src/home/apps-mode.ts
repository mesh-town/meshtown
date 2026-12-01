// Which apps go through the tunnel, read from the node's `tunnel` config block.
// The node always sends `apps_mode`: it infers the mode from the list when the file has none.

import type { TunnelConfig } from "../core/api-types-config.ts";

export type AppsMode = "all" | "selected";

/** The mode to show. No config yet gives "all": that is the node's default. */
export function appsMode(tunnel: Pick<TunnelConfig, "apps_mode"> | null | undefined): AppsMode {
  return tunnel?.apps_mode ?? "all";
}
