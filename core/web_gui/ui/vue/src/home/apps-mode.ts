// Which apps go through the tunnel, read from the node's `tunnel` config block.
// The saved `apps_mode` decides; an older node has none, and then a non-empty list means "selected".

import type { TunnelConfig } from "../core/api-types-config.ts";

export type AppsMode = "all" | "selected";

/** The mode to show. No config yet gives "all": that is the node's default. */
export function appsMode(tunnel: Pick<TunnelConfig, "apps" | "apps_mode"> | null | undefined): AppsMode {
  if (tunnel?.apps_mode) return tunnel.apps_mode;
  return (tunnel?.apps?.length ?? 0) > 0 ? "selected" : "all";
}
