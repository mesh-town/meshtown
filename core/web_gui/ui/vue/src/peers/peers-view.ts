/* The Members pane of a network tab: pure logic of the list. A row is a dot, the name and
 * id, the connection, the action. */

import { agoText } from "../common/words.ts";
import { forDevice } from "../common/device.ts";
import {
  PEERS_DOT_CLIENT, PEERS_DOT_EXIT, PEERS_OFFLINE, PEERS_OVERLOADED_LIMIT, PEERS_OVERLOADED_MEMORY, PEERS_OVERLOADED_OTHER, PEERS_OVERLOADED_SELF, PEERS_OVERLOADED_SHARE, PEERS_ONLINE, PEERS_RELAY, PEERS_SELF_EXIT_OFF, PEERS_SELF_EXIT_ON,
  peersOfflineSeenText, peersOlderTitleText, peersRttText,
} from "./peers-texts.ts";
import type { NodeState, PeerInfo } from "../core/api-types.ts";

type PeerActionKind = "self" | "chosen-ok" | "chosen-down" | "button" | "refused" | "none";

export function countryText(p: Pick<PeerInfo, "country">): string {
  return p.country || "";
}

export function versionText(p: Pick<PeerInfo, "version">): string {
  return typeof p.version === "string" ? p.version : "";
}

export function countryCell(p: Pick<PeerInfo, "country" | "version">): string {
  return countryText(p);
}

function versionCore(v: unknown): number[] | null {
  if (typeof v !== "string") return null;
  const core = v.split(/[-+]/)[0];
  return /^\d+\.\d+\.\d+$/.test(core) ? core.split(".").map(Number) : null;
}

function firstDiff(a: number[], b: number[]): number {
  return a.findIndex((n, i) => n !== b[i]);
}

export function isOlderVersion(peerVersion: unknown, ownVersion: unknown): boolean {
  const a = versionCore(peerVersion);
  const b = versionCore(ownVersion);
  if (!a || !b) return false;
  const i = firstDiff(a, b);
  return i >= 0 && a[i] < b[i];
}

export function olderMark(p: PeerInfo, state: NodeState): boolean {
  return !p.self && isOlderVersion(p.version, state.node.version);
}

export function olderTitle(p: PeerInfo, state: NodeState): string {
  if (!olderMark(p, state)) return "";
  return peersOlderTitleText(p.version, state.node.version);
}

export function formatSeen(sec: number | null | undefined): string {
  return agoText(sec) || "—";
}

function offlineText(p: PeerInfo): string {
  return p.last_seen_sec == null ? PEERS_OFFLINE : peersOfflineSeenText(formatSeen(p.last_seen_sec));
}

function onlineText(p: PeerInfo): string {
  const parts = [PEERS_ONLINE];
  if (p.rtt_ms != null) parts.push(peersRttText(p.rtt_ms));
  if (p.path === "relay") parts.push(PEERS_RELAY);
  return parts.join(" · ");
}

// The connection line: for "You" — whether sites can be opened through you, for the others — the state and the path.
export function peerMetaText(p: PeerInfo, state: NodeState): string {
  if (p.self) return forDevice(state.exit.enabled ? PEERS_SELF_EXIT_ON : PEERS_SELF_EXIT_OFF);
  return p.online ? onlineText(p) : offlineText(p);
}

const OVERLOAD_TITLES: Record<string, string> = {
  limit: PEERS_OVERLOADED_LIMIT, share: PEERS_OVERLOADED_SHARE, memory: PEERS_OVERLOADED_MEMORY,
};

// The Overloaded badge tooltip: the reason of the member, a fixed phrase for the own row; "" — no badge.
// An offline member is never marked (its record is not counted).
export function overloadTitle(p: Pick<PeerInfo, "self" | "online" | "overloaded">): string {
  if (!p.overloaded || (!p.self && !p.online)) return "";
  if (p.self) return PEERS_OVERLOADED_SELF;
  return OVERLOAD_TITLES[p.overloaded] || PEERS_OVERLOADED_OTHER;
}

type DotPeer = Pick<PeerInfo, "id_full" | "self" | "online" | "overloaded">;

// The exit role of a row: "via" — the exit of this computer, "client" — a member that uses this computer as exit.
function exitRole(p: DotPeer, chosen: string[], clients: string[]): "via" | "client" | "" {
  if (p.self) return "";
  if (chosen.includes(p.id_full)) return "via";
  return clients.includes(p.id_full) ? "client" : "";
}

function roleDotClass(role: "via" | "client", online: boolean): string {
  if (role === "via") return online ? "dot-exit" : "dot-red";
  return online ? "dot-client" : "dot-grey";
}

// The state dot class of a row. Overloaded first; then the exit colour of the exit, the client colour of its clients.
export function peerDotClass(p: DotPeer, chosen: string[] = [], clients: string[] = []): string {
  if (overloadTitle(p)) return "dot-orange";
  const role = exitRole(p, chosen, clients);
  if (role) return roleDotClass(role, !!p.online);
  return p.online || p.self ? "dot-green" : "dot-grey";
}

// The dot tooltip: names the exit colour or the client colour; "" for the other rows.
export function peerDotTitle(p: DotPeer, chosen: string[] = [], clients: string[] = []): string {
  const cls = peerDotClass(p, chosen, clients);
  if (cls !== "dot-exit" && cls !== "dot-client") return "";
  return exitRole(p, chosen, clients) === "via" ? PEERS_DOT_EXIT : PEERS_DOT_CLIENT;
}

// "You" first, the rest in snapshot order.
export function orderedPeers(peers: PeerInfo[] | null | undefined): PeerInfo[] {
  const list = peers || [];
  return list.filter((p) => p.self).concat(list.filter((p) => !p.self));
}

// The row action: { kind } — self | chosen-ok | chosen-down | button | refused | none. A member blocked on this
// computer (`blocked`) cannot be made the exit: no button.
export function peerAction(p: PeerInfo, chosen: string[], blocked = false): { kind: PeerActionKind } {
  if (p.self) return { kind: "self" };
  if (chosen.includes(p.id_full)) return { kind: p.online && p.exit !== false ? "chosen-ok" : "chosen-down" };
  if (blocked) return { kind: "none" };
  if (p.exit === true) return { kind: "button" };
  return { kind: p.exit === false ? "refused" : "none" };
}
