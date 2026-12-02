// Whether the node is the only member of its town: then the exit step has no one to choose.

import type { NodeState } from "../../core/api-types.ts";

export function isAlone(state: Partial<NodeState> | null): boolean {
  const peers = state?.peers ?? [];
  return !!state?.network && peers.every((p) => p.self === true);
}
