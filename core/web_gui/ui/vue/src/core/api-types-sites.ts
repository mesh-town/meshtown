/* Node API types of the site names: the lists of `ports` in the config and the rows of `ports` in the snapshot.
 * Types only; the shared header and rules are in `api-types.ts`. */

// ---------------------------------------------------------------- config

/** A site name this node shares (`ports.sites`); `ports` are TCP ports, `for` — `"all"` or a list of full ids. */
export interface SiteConfig {
  name: string;
  ports: number[];
  for: "all" | string[];
}

/** A site name of another member that this node uses (`ports.used_sites`); `node` — the full id of the host. */
export interface UsedSiteConfig {
  node: string;
  name: string;
}

// ---------------------------------------------------------------- snapshot

/** The last check of an own site (`SiteState::as_str`). */
export type SiteCheck = "unknown" | "ok" | "closed_address" | "no_answer";

/** An own site: the check is a String in the code, the values come from `SiteState::as_str`. */
export interface OwnSite {
  name: string;
  ports: number[];
  state: SiteCheck;
}

/** Why the last connection through a name was refused (`PortReach`). */
export type SiteReach = "offline" | "not_opened" | "no_service" | "timed_out" | "failed";

/** A site name of another node. `shared: false` — the name is used here, but the node has no record of it open to this node (`ports` is empty). */
export interface NetSite {
  node: string; // full id
  node_name: string | null;
  online: boolean;
  name: string;
  ports: number[];
  shared: boolean;
  used: boolean; // the name is in `ports.used_sites` of this node with this host
  last_error: SiteReach | null; // null after a success or before any attempt
}
