/* The first part of the header line with two or more networks: how sites open is decided by the network that carries
 * the browser proxy, which is not always the leading one. `null` — the usual line of the leading network. */

import { proxySlotOf } from "../core/exit-via.ts";
import { isMulti, netName, stateOf } from "../core/slots.ts";
import type { Store } from "../core/store.ts";
import { chosenExitIds } from "../common/exits.ts";
import { peerLabel } from "../common/words.ts";
import type { NodeState, PeerInfo } from "../core/api-types.ts";
import { chosenOf } from "./exit/exit-groups.ts";
import { busyLines, exitIsBusy } from "./exit/exit-busy.ts";
import { noCountryExitText } from "./exit/exit-country-texts.ts";
import { busyHeaderNetText, busyNetMainText } from "./exit/exit-busy-texts.ts";
import { netsViaText } from "./nets-texts.ts";

export interface RouteHead {
  level: "green" | "orange" | "red";
  text: string;
  /** Orange only: the panel lines of the overloaded exit (the header shows just `text`). */
  main?: string;
  sub?: string;
  hint?: string;
}

export const WONT_OPEN = "Sites won't open";
export const OPEN_DIRECTLY_RED = "Exit unavailable, sites open directly";
export const wontOpenLine = (strict: boolean): string => (strict ? WONT_OPEN : OPEN_DIRECTLY_RED);
const wontOpen = (strict: boolean): RouteHead => ({ level: "red", text: wontOpenLine(strict) });

// The member chosen as the exit, when it is known in the network and no longer offers an exit.
function stoppedOffering(peer: PeerInfo | undefined): boolean {
  return !!peer && peer.online && peer.exit !== true;
}

function viaHead(store: Store, slot: string, peer: PeerInfo, state: NodeState): RouteHead | null {
  if (slot === store.lead) return null;
  const who = peerLabel(peer, false, state.peers || []);
  const net = netName(store.nets, slot);
  const exit = (state.route?.exits || []).find((e) => e.id_full === peer.id_full);
  if (exitIsBusy(exit)) return { level: "orange", text: busyHeaderNetText(who, net), main: busyNetMainText(who, net), ...busyLines(exit, who) };
  return { level: "green", text: netsViaText(who, net) };
}

// The town has a chosen country and no online exit in it.
function downHead(state: NodeState, strict: boolean): RouteHead {
  const { country, exits } = state.route!;
  return country && !exits.length ? { level: "red", text: noCountryExitText(country, strict) } : wontOpen(strict);
}

function chosenHead(store: Store, slot: string): RouteHead | null {
  const state = stateOf(store, slot);
  if (!state) return null;
  const byCountry = state.route?.exits?.find((e) => e.by_country && e.active)?.id_full;
  const id = byCountry ?? chosenOf(store, slot, chosenExitIds(store))[0];
  const strict = state.socks?.strict === true;
  if (slot !== store.lead && state.route?.state === "unavailable") return downHead(state, strict);
  if (id === undefined) return null;
  const peer = (state.peers || []).find((p) => p.id_full === id);
  if (stoppedOffering(peer)) return wontOpen(strict);
  return peer ? viaHead(store, slot, peer, state) : null;
}

export function routeLine(store: Store): RouteHead | null {
  if (!isMulti(store)) return null;
  const slot = proxySlotOf(store);
  return slot === null ? wontOpen(true) : chosenHead(store, slot);
}
