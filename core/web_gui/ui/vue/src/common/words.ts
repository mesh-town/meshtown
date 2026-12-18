// Shared words and labels: the product name, peer names and error texts.
import type { Absence } from "../core/store.ts";
import { plural } from "./locale.ts";

/** A member for a label: `id` and an optional `name` are enough (`PeerInfo`, `ChosenExit`, etc.). */
interface NamedPeer {
  id: string;
  name?: string | null;
}

// An error for a text: `ApiError`, `Error` or anything from `catch` — only `message` and `body.message` are read.
interface ErrorWithBody {
  message?: unknown;
  body?: { message?: unknown } | null;
}

/* Page words shared by the sections: the network name in texts and the label of a
 * node without a name. `NET_NAME` must match `NET_NAME` in `core/node/output.rs`. */

export const NET_NAME = "Mesh Town";

// A note on a field set by a node startup flag (Home and Settings).
export const CLI_FIXED_NOTE = "set when " + NET_NAME + " started — you can't change it here";

export function anonymousPeerLabel(p: NamedPeer): string {
  return "member " + p.id;
}

// The node name for the first line of the list; without a name — "member <id>".
export function peerName(p: NamedPeer): string {
  return p.name && p.name.trim() ? p.name : anonymousPeerLabel(p);
}

/** The tail of the phrase "the exit is offline": when the exit is unreachable, some browsers go direct. */
// The title of the strict-route setting; the manual-setup text quotes it.
export const SETTINGS_TITLE_SOCKS_STRICT = "Open no sites while " + NET_NAME + " or your exit is unavailable";
export const EXIT_DOWN_TAIL = "sites open directly and see where you really are";
/** The same tail when the strict choice is on: there is no direct fallback. */
export const EXIT_DOWN_TAIL_STRICT = "sites don't open";

const nameKey = (p: NamedPeer): string => (p.name || "").trim().toLowerCase();

// Another member of `all` (by id) with the same name — the id is needed to tell them apart.
function sharesName(p: NamedPeer, all: NamedPeer[]): boolean {
  return all.some((o) => o.id !== p.id && nameKey(o) === nameKey(p));
}

// The name; "name (id)" only when `all` holds another member with the same name; without a name —
// "member <id>" (a column header is a standalone label) or just the id.
export function peerLabel(p: NamedPeer, withAnonymousTag?: boolean, all: NamedPeer[] = []): string {
  if (p.name && p.name.trim()) return sharesName(p, all) ? p.name + " (" + p.id + ")" : p.name;
  return withAnonymousTag ? anonymousPeerLabel(p) : p.id;
}

// ' "name"' for phrases like 'into the network "family"'; no label or an empty one — an empty string, so that
// the text never contains '"null"'.
export function quotedNet(label: unknown): string {
  return typeof label === "string" && label.trim() ? ' "' + label + '"' : "";
}

// The first letter uppercase (a node message at the start of a sentence); empty — "". The program name
// at the start stays as is, as everywhere on the page and in the tray: "Mesh Town is not responding".
export function upperFirst(text: unknown): string {
  if (typeof text !== "string" || !text) return "";
  if (text.startsWith(NET_NAME)) return text;
  return text[0].toUpperCase() + text.slice(1);
}

// The first letter lowercase, only if the second is lowercase too ("Node" → "node", "DNS" stays).
export function lowerFirst(text: string): string {
  if (text.startsWith(NET_NAME)) return text;
  const isWord = text.length > 1 && text[0] !== text[0].toLowerCase() && text[1] === text[1].toLowerCase() && text[1] !== text[1].toUpperCase();
  return isWord ? text[0].toLowerCase() + text.slice(1) : text;
}

// The reason for a failure: the node message from the response body, otherwise the error message; neither — "".
export function errReason(err: unknown): string {
  const e = err as ErrorWithBody | null | undefined;
  return String((e && e.body && e.body.message) || (e && e.message) || "").trim();
}

// "Couldn't {action}: {reason}"; no reason — "Couldn't {action} — {hint}".
export function failText(action: string, err: unknown, hint: string = "try again"): string {
  const reason = errReason(err);
  if (!reason) return "Couldn't " + action + " — " + hint;
  return "Couldn't " + action + ": " + lowerFirst(reason);
}

const unitsAgo = (n: number, one: string, other: string): string => n + " " + plural(n, one, other) + " ago";

// "just now" / "N min ago" / "N hours ago" / "N days ago"; not a number — "".
export function agoText(sec: unknown): string {
  if (typeof sec !== "number" || !Number.isFinite(sec)) return "";
  if (sec < 60) return "just now";
  if (sec < 3600) return Math.floor(sec / 60) + " min ago";
  if (sec < 86400) return unitsAgo(Math.floor(sec / 3600), "hour", "hours");
  return unitsAgo(Math.floor(sec / 86400), "day", "days");
}

// The exit choice label: the single source.
export const EXIT_VIA_HIM = "Use as exit";

export function exitViaText(name: string): string {
  return "Use " + name + " as exit";
}

// Phrases about how sites open — as in the tray: they speak of the browser with the proxy.
export const ROUTE_DIRECT_TEXT = "In the browser, sites open directly";

export function routeViaText(label: string): string {
  return "In the browser, sites open through " + label;
}

// With the virtual network on, the panel speaks of the apps, not of the browser.
export const ROUTE_VPN_NO_EXIT_TEXT = "The virtual network is on, but you haven't chosen an exit — apps connect directly";
export function routeViaVpnText(label: string, apps: "all" | "selected"): string {
  return (apps === "all" ? "All apps connect through " : "The chosen apps connect through ") + label;
}

// The short phrase for the header: a browser says what sites do, the app names the exit.
export const ROUTE_LINE_DIRECT = "Sites open directly";
export const ROUTE_LINE_APP_DIRECT = "Exit: none, sites open directly";
export const routeLineViaText = (label: string): string => "Sites open through " + label;
export const routeLineAppViaText = (label: string): string => "Exit: " + label;

// The page couldn't reach the node: the program is named by name, as in "{NET_NAME} is stopped".
export const NOT_RESPONDING_TEXT = NET_NAME + " is not responding";

const START_HINT = "To start it, click the " + NET_NAME + " icon near the clock and choose \"Start " + NET_NAME + "\".";
export const START_HINT_APP = "To start it, open the " + NET_NAME + " app.";

// The "the page gets no snapshots" texts — shared by the header and the Home panel.
export const ABSENCE_TEXT: Record<Absence, string> = {
  token: "You need a new link to this page",
  silent: NOT_RESPONDING_TEXT,
  stopped: NET_NAME + " is stopped",
};

export const ABSENCE_HINT: Record<Absence, string> = { token: "", silent: START_HINT, stopped: START_HINT };

// The creator of the network is alone: the header and Home use the same words.
export const ALONE_TEXT = "only you for now";
export const ALONE_INVITE_TEXT = "Click \"Invite a member\". Send the invite. The new member appears here when they connect.";

// Three network states: the header and Home take their words from here.
export const NET_LOADING_TEXT = "Loading…";
export const ALONE_INVITE_SHORT = "invite members";

export function offlineOthersText(n: number): string {
  return n === 1 ? "the other member is offline" : "all other members are offline";
}

// The address directory is unavailable after 60 s of running: lead to an invite.
export const NO_CATALOG_SHORT = "no other members yet";
export const NO_CATALOG_INVITE_TEXT = NET_NAME + " can't reach the address directory that helps members find each other. Invite members anyway: the invite contains your address, so they can connect without the directory.";

export function noCatalogOthersText(n: number): string {
  const first = offlineOthersText(n);
  return first.charAt(0).toUpperCase() + first.slice(1) + ", and the address directory that helps members find each other is unavailable. Wait until a member is online.";
}
