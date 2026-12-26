/* The `log.readers` setting of a town ↔ the choice on the page. Pure functions. */

import type { PeerInfo } from "../core/api-types.ts";
import { audienceCandidatesWith, audienceOf } from "../ports/ports-view.ts";
import type { AudienceMode } from "../ports/ports-view.ts";

/** No key or `null` — off. */
export type LogReaders = "all" | string[] | null | undefined;

export interface ReadersChoice {
  on: boolean;
  mode: AudienceMode;
  selected: string[];
}

/** `marks` — the members ticked earlier: "all" keeps them for the way back to "Selected members". */
export function choiceOf(readers: LogReaders, peers: PeerInfo[] | null | undefined, marks: string[]): ReadersChoice {
  if (readers == null) return { on: false, mode: "nodes", selected: [] };
  if (readers === "all") return { on: true, mode: "all", selected: marks };
  const selected = audienceOf("nodes", readers, audienceCandidatesWith(peers, readers)) as string[];
  return { on: true, mode: "nodes", selected };
}
