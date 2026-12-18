/* The header status line and the identity strip — pure functions without Vue. The phrase "how sites open right now" comes from Home (`statePanel`). */

import type { ConfigFileInfo, NodeState, PeerInfo } from "../core/api-types.ts";
import type { Conn } from "./conn.ts";
import { fieldErrorLine } from "../settings/settings-fields.ts";
import { ABSENCE_TEXT, ALONE_INVITE_SHORT, ALONE_TEXT, NET_LOADING_TEXT, NO_CATALOG_SHORT, NOT_RESPONDING_TEXT, offlineOthersText, quotedNet } from "../common/words.ts";
import { IDENTITY_DECLINED_NOTE, IDENTITY_PRESERVED_NOTE, IDENTITY_PROBLEM_NOTE, restartConsequenceText } from "./shell-texts.ts";
import type { MembersReply } from "../members/members-types.ts";
import { bannedStatusText } from "../members/members-texts.ts";
import { forDevice } from "../common/device.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { statePanel } from "../home/home-view.ts";
import { wontOpenLine } from "../home/route-line.ts";
import type { RouteHead } from "../home/route-line.ts";
import { netPhase } from "../home/home-words.ts";
import { joinProgress } from "../home/join/join-progress.ts";
import type { NetPhase } from "../home/home-words.ts";
import { STATUS_HIM, STATUS_NETWORK_SEP, STATUS_NOT_JOINED, STATUS_STARTING, STATUS_STOPPING, STATUS_THIS_COMPUTER, statusOnlineOthersText, statusStartFailedText } from "./status-texts.ts";

import type { Refused } from "../peers/admission-refused.ts";
export type { Refused };
type StatusLevel = "green" | "orange" | "red" | "grey";
export interface StatusLine {
  level: StatusLevel;
  text: string;
  alert?: boolean;
}
export interface IdentityStripView {
  cls: string;
  text: string;
  details?: string;
}

const grey = (text: string): StatusLine => ({ level: "grey", text });

const WAIT_TEXT = new Map<string, string>([
  ["starting", STATUS_STARTING],
  ["stopping", STATUS_STOPPING],
]);

// The header speaks about the others (it does not count itself) and uses the word "more"; Home counts everyone, you included.
export function othersOnlineText(state: Partial<NodeState> | null | undefined): string {
  const rest = ((state && state.peers) || []).filter((p) => !p.self);
  const tail = OTHERS_TAIL.get(netPhase(state)) as (others: PeerInfo[]) => string;
  return tail(rest);
}

function onlineOthersText(n: number): string {
  return statusOnlineOthersText(n);
}

const OTHERS_TAIL = new Map<NetPhase, (others: PeerInfo[]) => string>([
  ["online", (rest) => onlineOthersText(rest.filter((p) => p.online).length)],
  ["loading", () => NET_LOADING_TEXT],
  ["no_catalog", (rest) => (rest.length === 0 ? NO_CATALOG_SHORT : offlineOthersText(rest.length))],
  ["offline", (rest) => offlineOthersText(rest.length)],
  ["alone", () => (inAppPage() ? ALONE_TEXT : ALONE_INVITE_SHORT)],
]);

function absenceLine(state: NodeState | null, conn: Conn): StatusLine | null {
  if (conn.awaitingToken) return grey(ABSENCE_TEXT.token);
  if (!state || (conn.strip && conn.strip.kind === "disconnected")) return grey(ABSENCE_TEXT.silent);
  return conn.stopped ? grey(ABSENCE_TEXT.stopped) : null;
}

function waitingLine(state: NodeState): StatusLine | null {
  const text = WAIT_TEXT.get(state.node && state.node.status);
  return text ? grey(text) : null;
}

// This computer was banned from the network (or left it) but the node still reports the network.
function excludedLine(state: NodeState): StatusLine | null {
  if (!state.network || !(state.members && state.members.me_excluded)) return null;
  return { level: "red", text: bannedStatusText(state.network.label) };
}

// The last start failed: the node fell back to "no network" and keeps the reason.
function startFailedLine(state: NodeState): StatusLine | null {
  const reason = state.node && state.node.start_error;
  if (!reason) return null;
  return { level: "red", text: statusStartFailedText(reason) };
}

// The node is looking for the network by invite (`invite_join`) — the header says the same as Home, not "not joined yet".
function noNetworkLine(state: NodeState): StatusLine | null {
  if (state.network) return null;
  const progress = joinProgress(state);
  return grey(progress && progress.phase === "searching" ? progress.main : STATUS_NOT_JOINED);
}

// A browser header names the network without the word "network" and quotes; no label — no segment.
function plainNet(label: unknown): string {
  return typeof label === "string" && label.trim() ? " · " + label : "";
}

// The route override decides; without it a held admission refusal paints the line red; otherwise the node's own route.
function routePart(state: NodeState, route: RouteHead | null, refused: Refused | null): { level: StatusLevel; line: string } {
  if (route) return { level: route.level, line: route.text };
  if (refused) return { level: "red", line: wontOpenLine(state.socks?.strict === true) };
  const own = statePanel(state);
  return { level: own.level, line: own.line ?? own.main };
}

function joinedNetworkLine(state: NodeState & { network: NonNullable<NodeState["network"]> }, route: RouteHead | null, refused: Refused | null): StatusLine {
  const panel = routePart(state, route, refused);
  const tail = inAppPage() ? quotedNet(state.network.label).replace(/^ /, STATUS_NETWORK_SEP) : plainNet(state.network.label);
  return { level: panel.level, text: panel.line + tail + " · " + othersOnlineText(state) };
}

// `{ level: "green"|"red"|"grey", text }` — in the order of the branches. `route` (several networks) replaces
// the "how sites open" part of the leading network's line.
export function statusLine(state: NodeState | null, conn: Conn, _members: MembersReply | null = null, route: RouteHead | null = null, refused: Refused | null = null): StatusLine {
  return absenceLine(state, conn) || (state && (waitingLine(state) || startFailedLine(state) || noNetworkLine(state) || excludedLine(state) || joinedNetworkLine(state as Parameters<typeof joinedNetworkLine>[0], route, refused))) || grey(NOT_RESPONDING_TEXT);
}

// The reason text comes from the node (`file.message`/`field_errors`) and is not made up.
function reasonText(fileBlock: ConfigFileInfo | null | undefined): string {
  if (!fileBlock) return "";
  const parts = fileBlock.message ? [fileBlock.message] : [];
  for (const fe of fileBlock.field_errors || []) parts.push(fieldErrorLine(fe));
  return parts.join("; ");
}

function consequence(): string {
  return restartConsequenceText(forDevice(STATUS_THIS_COMPUTER));
}

function withDetails(view: IdentityStripView, reason: string): IdentityStripView {
  return reason ? { ...view, details: reason } : view;
}

// The node reports only `overwrite_refused`: the advice "delete the file" is dangerous — the file may hold
// the only copy of the network key.
function preservedView(reason: string): IdentityStripView {
  return withDetails({ cls: "identity-strip-preserved", text: IDENTITY_PRESERVED_NOTE + consequence() }, reason);
}

function declinedView(reason: string): IdentityStripView {
  return withDetails({ cls: "identity-strip-declined", text: IDENTITY_DECLINED_NOTE }, reason);
}

function problemView(reason: string, path: string): IdentityStripView {
  const where = path ? " (" + path + ")" : "";
  return withDetails({ cls: "identity-strip-problem", text: IDENTITY_PROBLEM_NOTE + where + ". " + consequence() }, reason);
}

const IDENTITY_VIEWS = new Map<string | null, (reason: string) => IdentityStripView>([
  ["declined", declinedView],
  ["file_preserved", preservedView],
]);

// The "identity is temporary" strip → `{ cls, text }`; otherwise `null`.
export function identityStrip(state: NodeState | null, configFile: ConfigFileInfo | null | undefined): IdentityStripView | null {
  const node = state && state.node;
  if (!node || node.identity !== "temporary") return null;
  const reason = reasonText(configFile);
  const view = IDENTITY_VIEWS.get(node.identity_reason);
  return view ? view(reason) : problemView(reason, (configFile && configFile.path) || "");
}
