// Texts of the "Networks" tab: connection, the old-version mark, action captions.

import { forDevice } from "../common/device.ts";

export function peersOlderTitleText(peerVersion: string | null | undefined, ownVersion: string | null | undefined): string {
  return "This member has Mesh Town " + peerVersion + ", you have " + ownVersion + ". Ask them to update Mesh Town.";
}

export const PEERS_OFFLINE = "offline";

export function peersOfflineSeenText(seen: string): string {
  return "offline · last seen " + seen;
}

export const PEERS_ONLINE = "online";
export const PEERS_DIRECT = "direct";
export const PEERS_RELAY = "through another member";

export function peersRttText(ms: number): string {
  return ms + " ms";
}

export const PEERS_SELF_EXIT_ON = "Others can open sites through you";
export const PEERS_SELF_EXIT_OFF = "Others can't open sites through you";

export const PEERS_NO_STORE = "PeersSection: store not provided (STORE_KEY)";
export const PEERS_LOADING = "Loading…";
export const PEERS_YOU_PREFIX = "You: ";
export const PEERS_OLDER = "older version";
export const PEERS_EDIT = "Rename";
export const PEERS_CHOSEN_OK = "✓ Your exit";
export const PEERS_CHOSEN_DOWN = "Your exit — unavailable right now";
export const PEERS_OVERLOADED_BADGE = "Overloaded";
export const PEERS_OVERLOADED_SELF = "This computer refuses connections from members.";
export const PEERS_OVERLOADED_LIMIT = "It has reached its connection limit.";
export const PEERS_OVERLOADED_SHARE = "Some members use all the connections it allows for each member.";
export const PEERS_OVERLOADED_MEMORY = "It is low on memory and refuses new connections.";
export const PEERS_OVERLOADED_OTHER = "It refuses some new connections.";
export const PEERS_REFUSED = "Not available as an exit";

// Several networks: the tab row, the tab header, the hint.
export const PEERS_INVITE_ONE = "Invite a member";
export const PEERS_TAB_ADD = "Join or create another network";
export const PEERS_TAB_ADD_FULL = "Mesh Town can be in up to 8 networks at once";
export const PEERS_TAB_ADD_MARK = "+";
export const PEERS_TAB_JOINING = "Joining the network…";
export const PEERS_TAB_JOINING_SUB = "joining…";
export const PEERS_ADMIN_BADGE = "Admin";
export const PEERS_TAB_DELETED_SUB = "deleted";
export const PEERS_TAB_REFUSED_SUB = "not accepted";
export const PEERS_TAB_BROKEN_SUB = "can't start";

export const peersTabBrokenTitle = (net: string): string => `${net} — can't start: its saved settings can't be read`;

export const peersBrokenNet = (): string =>
  "This network can't start: its saved settings can't be read, for example a network key from an older version. Ask an admin for a new invite to join it again.";
export const PEERS_NEW_NET = "New network";
const PEERS_TAB_NO_CONN = "no connection";
export const PEERS_NETS_HINT_OK = "OK";
export const PEERS_NETS_HINT_KEY = "meshtown.netsHintSeen";

// "only you" · "you and 1 other, online" · "you and 2 others, both online" · "you and 5 others, all online" · "you and 5 others, 3 online".
export function peersWhoText(online: number, total: number): string {
  if (total <= 0) return "only you";
  const others = `you and ${total} ${total === 1 ? "other" : "others"}, `;
  if (online !== total) return `${others}${online} online`;
  if (total === 1) return others + "online";
  return others + (total === 2 ? "both" : "all") + " online";
}

// "You and 5 others · 4 online": the who-text with a capital, its two halves joined by " · ".
export function peersNetLine(who: string): string {
  return who.charAt(0).toUpperCase() + who.slice(1).replace(", ", " · ");
}

export function peersTabSub(online: number, down: boolean): string {
  return down ? PEERS_TAB_NO_CONN : `${online} online`;
}

export function peersTabTitle(net: string, online: number, total: number, down: boolean): string {
  return down ? `${net} — no connection` : `${net} — ${online} of ${total} members online`;
}

export function peersVotesTitle(n: number): string {
  return `${n} to confirm`;
}

export function peersNetsHint(n: number, inApp = false): string {
  const own = inApp ? `Your name and "Leave network"` : `Your name, "Let members open sites" and "Leave network"`;
  return `You’re now in ${n} networks. Each network has its own tab here. ${own} are now in each network’s tab.`;
}

/** How long the refusal has to stand before the plate shows: right after joining "0 online" is normal. */
export const ADMISSION_REFUSED_DELAY_MS = 15_000;

export const ADMISSION_REFUSED_TITLE = (net: string): string => forDevice("This computer can't connect to ") + `"${net}"`;
const NO_ONE_ELSE = (net: string): string => `and no other member of "${net}" is online.`;
export const ADMISSION_REFUSED_ONE = (name: string, net: string): string => forDevice(`${name} refuses to accept this computer, `) + NO_ONE_ELSE(net);
export const ADMISSION_REFUSED_MANY = (list: string, net: string): string => forDevice(`${list} refuse to accept this computer, `) + NO_ONE_ELSE(net);
export const ADMISSION_REFUSED_NONE = (net: string): string => forDevice(`Members of "${net}" refuse to accept this computer, `) + "and no other member is online.";
const UNTIL_THEN = (net: string): string => ` Until then, sites won't open through "${net}".`;
/** What to do: an admin accepts the computer. */
export function admissionRefusedAsk(net: string): string {
  return `Ask an admin of "${net}" ` + forDevice("to accept this computer.") + UNTIL_THEN(net);
}

// 'a' · 'a and b' · 'a, b and c' · 'a, b, c and 2 more'
export function admissionRefusedList(names: string[]): string {
  const shown = names.slice(0, 3);
  const more = names.length - shown.length;
  if (more > 0) return `${shown.join(", ")} and ${more} more`;
  const last = shown.pop();
  return shown.length === 0 ? (last ?? "") : `${shown.join(", ")} and ${last}`;
}

// Sub-tabs of a network tab.
export const NET_SUB_MEMBERS = "Members";
export const NET_SUB_SERVICES = "Shared ports";
export const NET_SUB_DEVICE = "Device settings";
export const NET_SUBS_LABEL = "Network sections";

// The small note after a member's name: how an admin labelled the invite this member came in with.
// Nothing when there is no label or it only repeats the name.
export function invitedAsText(name: string, label: string | null | undefined): string {
  const clean = (label ?? "").trim();
  if (!clean || clean === name) return "";
  return `(invited as "${clean}")`;
}

export const PEERS_TRAFFIC_VIA_THEM = "Your traffic: ";
export const PEERS_TRAFFIC_VIA_YOU = "Their traffic: ";
export const PEERS_TRAFFIC_TITLE = "Last 7 days. Your traffic: what you sent and received through their exit. Their traffic: what they sent and received through your exit.";
