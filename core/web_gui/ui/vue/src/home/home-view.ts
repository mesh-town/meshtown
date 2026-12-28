/* The "Home" layout by snapshot — pure functions without Vue: the mode (setup or normal view),
 * the setup step, the "how sites open right now" panel, the place of the join card, the card order. */

import {
  ABSENCE_HINT, ABSENCE_TEXT, START_HINT_APP, CLI_FIXED_NOTE, EXIT_DOWN_TAIL, EXIT_DOWN_TAIL_STRICT, ROUTE_DIRECT_TEXT, ROUTE_VPN_NO_EXIT_TEXT, ROUTE_LINE_APP_DIRECT, ROUTE_LINE_DIRECT,
  peerLabel, routeLineAppViaText, routeLineViaText, routeViaText, routeViaVpnText,
} from "../common/words.ts";
import type { Absence } from "../core/store.ts";
import type { ChosenExit, ConfigDocument, ConfigMeta, NetBrief, NodeState, PeerInfo, SlotSlice } from "../core/api-types.ts";
import { netName } from "../core/slots.ts";
import { getPath } from "../settings/settings-fields.ts";
import { metaHas } from "../settings/settings-view.ts";
import { inAppPage, proxyView } from "./browser/browser-setup.ts";
import { busyLines, exitIsBusy } from "./exit/exit-busy.ts";
import { busyHeaderNetText, busyHeaderText, busyMainText, busyNetMainText } from "./exit/exit-busy-texts.ts";
import { noCountryExitText } from "./exit/exit-country-texts.ts";
import { exitCandidates } from "./exit/exit-list.ts";
import type { SetupMark } from "./home-actions.ts";
import {
  HOME_DIRECT_NONE, HOME_DIRECT_PICK, HOME_EXITS_NOT_OFFERED, HOME_EXITS_OFFLINE, HOME_PROXY_OFF_PANEL, HOME_EXIT_CHOSEN_FALLBACK, HOME_LINK_ONLINE, HOME_LINK_SLOWER,
  HOME_WAIT_STARTING, HOME_WAIT_STOPPING, notOfferedPeerText, offlinePeerText, rttMsText,
} from "./home-flow-texts.ts";
import {
  HOME_VPN_FAILED, HOME_VPN_OFF_MAIN, HOME_VPN_OFF_MAIN_PROXY, HOME_VPN_OFF_SUB, HOME_VPN_OFF_SUB_NO_EXIT, HOME_VPN_REFUSED_SUB, HOME_VPN_STARTING,
} from "./home-card-texts.ts";
import type { JoinProgress } from "./join/join-progress.ts";
import type { RouteHead } from "./route-line.ts";
import { peersWhoText } from "../peers/peers-texts.ts";
import {
  NETS_DIRECT, NETS_NO_CONNECTION, netsAdmittingTail, netsChipShort, netsChipText, netsExitOfflineText, netsExitRemovedText,
  netsNoLinkText, netsViaText,
} from "./nets-texts.ts";

type Snapshot = Partial<NodeState> | null;
export type HomeMode = "wizard" | "normal";
export type PanelLevel = "green" | "orange" | "red" | "grey";
export type PanelAction = "pick-other" | "direct" | "vpn-on" | "vpn-cancel" | "join";
export interface StatePanelView {
  level: PanelLevel;
  main: string;
  /** The short route phrase for the header. */
  line?: string;
  sub: string;
  /** The "what to do" line under the second one (an overloaded exit). */
  hint?: string;
  actions: PanelAction[];
  busy?: boolean;
}
export type CardKey = "nets" | "invite" | "exit" | "row";
type OrderVariant = "A" | "B" | "V";

// The name from settings, otherwise from the handshake (the `peers[]` row with `self`).
export function nodeNameFieldValue(config: ConfigDocument | null, state: Snapshot): string {
  const fromConfig = getPath(config, "node.name") as string | null | undefined;
  return fromConfig !== null && fromConfig !== undefined ? fromConfig : handshakeName(state || {});
}

function handshakeName(st: Partial<NodeState>): string {
  const self = (st.peers || []).find((p) => p.self);
  return (self && self.name) || "";
}

// A settings field by `configMeta`: read-only and the "set at node startup" note.
export function configFieldAccess(meta: ConfigMeta | null | undefined, path: string): { readOnly: boolean; cliNote: string } {
  return {
    readOnly: metaHas(meta, "read_only", path),
    cliNote: metaHas(meta, "cli_overrides", path) ? CLI_FIXED_NOTE : "",
  };
}

// Card order in a network: "A" — the exit choice first, "B" — the invite first, "V" — B while
// no one lets sites through them, otherwise A.
export const HOME_ORDER: OrderVariant = "V";

const MARK_STEPS = new Map<string | null, number>([["exit", 2], ["browser", 3]]);

export function hasNet(state: Snapshot): boolean {
  return !!(state && state.network);
}

// The setup step 1…3; 0 — the setup is not needed.
export function wizardStep(state: Snapshot, setupMark: SetupMark | string | null): number {
  if (!hasNet(state)) return 1;
  return MARK_STEPS.get(setupMark) || 0;
}

export function homeMode(state: Snapshot, setupMark: SetupMark | string | null): HomeMode {
  return wizardStep(state, setupMark) ? "wizard" : "normal";
}

export type HomeTab = "main" | "wizard";

// The open tab of "Home": an explicit choice, otherwise by mode (the setup — the setup tab).
export function activeTabOf(explicit: HomeTab | null, mode: HomeMode): HomeTab {
  return explicit || (mode === "wizard" ? "wizard" : "main");
}

function panel(level: PanelLevel, main: string, sub = "", actions: PanelAction[] = []): StatePanelView {
  return { level, main, line: main, sub, actions };
}

const WAIT_TEXT = new Map<string | undefined, string>([
  ["starting", HOME_WAIT_STARTING],
  ["stopping", HOME_WAIT_STOPPING],
]);

// The join progress by invite: searching and joining — a grey panel with a spinner, a node refusal — a red one.
function progressPanel(p: JoinProgress): StatePanelView {
  const refused = p.phase === "refused";
  return { level: refused ? "red" : "grey", main: p.main, line: p.main, sub: p.sub, actions: [], busy: !refused };
}

function absencePanel(absent: Absence): StatePanelView {
  const hint = inAppPage() && ABSENCE_HINT[absent] ? START_HINT_APP : ABSENCE_HINT[absent];
  return panel("grey", ABSENCE_TEXT[absent], hint);
}

/** With several networks: names the network of an exit and whether that network has lost its link. */
export interface PanelCtx {
  multi: boolean;
  netOf: (peerId: string) => string | null;
  linkDown?: (peerId: string) => boolean;
  /** The header verdict; a red one means sites will not open, whatever the leading network says. */
  head?: RouteHead | null;
  /** The VPN is on: which apps it carries. Texts of one network only. */
  vpn?: "all" | "selected" | null;
  /** The VPN tile is chosen: while the VPN is not running the panel says so and offers to turn it on. */
  vpnWanted?: boolean;
  /** A turn-on request is in flight or was refused (the node's own `starting` and `error` count too). */
  vpnBusy?: boolean;
  vpnFailed?: boolean;
  /** The person refused the administrator prompt: the panel says "off" and why, not an error. */
  vpnRefused?: boolean;
}

// The VPN is wanted, one network, not running: busy while starting, refused prompt as "off" with the reason, red after a failure, otherwise orange with the button.
function vpnOffPanel(state: Partial<NodeState>, ctx?: PanelCtx): StatePanelView | null {
  const status = state.tunnel?.status;
  if (!ctx?.vpnWanted || ctx.multi || !state.tunnel || status === "on") return null;
  if (ctx.vpnBusy || status === "starting") return { level: "orange", main: HOME_VPN_STARTING, line: HOME_VPN_STARTING, sub: "", actions: ["vpn-cancel"], busy: true };
  if (ctx.vpnRefused) return { level: "orange", main: HOME_VPN_OFF_MAIN, line: HOME_VPN_OFF_MAIN, sub: HOME_VPN_REFUSED_SUB, actions: ["vpn-on"] };
  if (ctx.vpnFailed || status === "error") return { level: "red", main: HOME_VPN_FAILED, line: HOME_VPN_FAILED, sub: state.tunnel.error ?? "", actions: ["vpn-on"] };
  const exit = (state.route?.exits || []).find((e) => e.active);
  const sub = exit ? HOME_VPN_OFF_SUB(peerLabel(exit, false, state.peers || [])) : HOME_VPN_OFF_SUB_NO_EXIT;
  const main = proxyView(state).on ? HOME_VPN_OFF_MAIN_PROXY : HOME_VPN_OFF_MAIN;
  return { level: "orange", main, line: main, sub, actions: ["vpn-on"] };
}

/** The panel already offers to turn the VPN on or says it is turning on: the power block would only repeat it. */
export function panelCoversVpn(p: StatePanelView): boolean {
  return p.actions.includes("vpn-on") || (p.busy === true && p.main === HOME_VPN_STARTING);
}

// The proxy is off and the virtual network does not carry the traffic: the browser opens sites without the program.
function proxyOffPanel(state: Partial<NodeState>, ctx: PanelCtx | undefined, level: PanelLevel): StatePanelView | null {
  if (!state.socks || ctx?.vpn || ctx?.multi || inAppPage() || proxyView(state).on) return null;
  return { ...panel(level, HOME_PROXY_OFF_PANEL), line: HOME_PROXY_OFF_PANEL };
}

function directPanel(state: Partial<NodeState>, ctx?: PanelCtx): StatePanelView {
  const off = proxyOffPanel(state, ctx, "green");
  if (off) return off;
  if (ctx?.multi) return { ...panel("green", NETS_DIRECT, HOME_DIRECT_PICK) };
  const some = exitCandidates(state, [], []).length > 0;
  const line = inAppPage() ? ROUTE_LINE_APP_DIRECT : ROUTE_LINE_DIRECT;
  const main = ctx?.vpn && !inAppPage() ? ROUTE_VPN_NO_EXIT_TEXT : ROUTE_DIRECT_TEXT;
  return { ...panel("green", inAppPage() ? line : main, some ? HOME_DIRECT_PICK : HOME_DIRECT_NONE), line };
}

function linkTail(peer: PeerInfo | undefined): string {
  if (!peer) return "";
  const rtt = peer.rtt_ms != null ? [rttMsText(peer.rtt_ms)] : [];
  const slower = peer.path === "relay" ? [HOME_LINK_SLOWER] : [];
  return [HOME_LINK_ONLINE, ...rtt, ...slower].join(" · ");
}

// The chosen exit is overloaded: an orange panel; the header phrase is short, the panel says what may go wrong and what to do.
function busyPanel(exit: ChosenExit, who: string, net: string | null): StatePanelView {
  const main = net === null ? busyMainText(who) : busyNetMainText(who, net);
  const line = net === null ? busyHeaderText(who) : busyHeaderNetText(who, net);
  return { level: "orange", main, line, ...busyLines(exit, who), actions: ["pick-other"] };
}

function exitPanel(state: Partial<NodeState>, ctx?: PanelCtx): StatePanelView {
  const active = (state.route?.exits || []).find((e) => e.active);
  const peers = state.peers || [];
  const who = active ? peerLabel(active, false, peers) : HOME_EXIT_CHOSEN_FALLBACK;
  const peer = peers.find((p) => active && p.id_full === active.id_full);
  const net = active && ctx?.multi ? ctx.netOf(active.id_full) : null;
  if (exitIsBusy(active)) return busyPanel(active, who, net);
  const off = proxyOffPanel(state, ctx, "green");
  if (off) return off;
  if (net !== null) return { ...panel("green", netsViaText(who, net), linkTail(peer)) };
  const app = inAppPage();
  const line = app ? routeLineAppViaText(who) : routeLineViaText(who);
  const via = ctx?.vpn ? routeViaVpnText(who, ctx.vpn) : routeViaText(who);
  return { ...panel("green", app ? line : via, linkTail(peer)), line };
}

function multiUnavailable(exit: ChosenExit, who: string, ctx: PanelCtx, strict: boolean): StatePanelView | null {
  const net = ctx.netOf(exit.id_full);
  if (net === null) return null;
  const text = exit.removed ? netsExitRemovedText(who, net) : ctx.linkDown?.(exit.id_full) ? netsNoLinkText(who, net) : netsExitOfflineText(who, net, strict);
  return panel("red", text, "", ["pick-other"]);
}

// An exit that is online but no longer offers an exit is not "offline".
function unavailableWho(exits: ChosenExit[], peers: PeerInfo[]): string {
  const stopped = exits.length > 0 && exits.every((e) => e.online && e.exit !== true);
  if (exits.length !== 1) return stopped ? HOME_EXITS_NOT_OFFERED : HOME_EXITS_OFFLINE;
  const label = peerLabel(exits[0], false, peers);
  return stopped ? notOfferedPeerText(label) : offlinePeerText(label);
}

function unavailablePanel(state: Partial<NodeState>, ctx?: PanelCtx): StatePanelView {
  const exits: ChosenExit[] = state.route?.exits || [];
  const multi = ctx?.multi && exits.length === 1 ? multiUnavailable(exits[0], peerLabel(exits[0], false, state.peers || []), ctx, state.socks?.strict === true) : null;
  if (multi) return multi;
  const country = state.route?.country;
  if (country && !exits.length) return panel("red", noCountryExitText(country, state.socks?.strict === true), "", ["pick-other", "direct"]);
  return panel("red", unavailableWho(exits, state.peers || []) + " — " + (state.socks?.strict === true ? EXIT_DOWN_TAIL_STRICT : EXIT_DOWN_TAIL), "", ["pick-other", "direct"]);
}

const ROUTE_PANELS = new Map<string | undefined, (state: Partial<NodeState>, ctx?: PanelCtx) => StatePanelView>([["exit", exitPanel], ["unavailable", unavailablePanel]]);

function routePanel(state: Partial<NodeState>, ctx?: PanelCtx): StatePanelView {
  const route = state.route;
  if (ctx?.multi && ctx.head?.level === "red") return panel("red", ctx.head.text, "", ["pick-other"]);
  if (ctx?.multi && ctx.head?.level === "orange") return { level: "orange", main: ctx.head.main ?? ctx.head.text, line: ctx.head.text, sub: ctx.head.sub ?? "", hint: ctx.head.hint, actions: ["pick-other"] };
  if (ctx?.multi && ctx.head?.level === "green") return panel("green", ctx.head.text);
  return (ROUTE_PANELS.get(route && route.state) || directPanel)(state, ctx);
}

// `{ level: "green"|"orange"|"red"|"grey", main, sub, actions }`; an empty snapshot gives no exception.
// `absent` — the page gets no snapshots (`store.absence`): it comes before the snapshot.
export function statePanel(state: Snapshot, absent: Absence | null = null, progress: JoinProgress | null = null, ctx?: PanelCtx): StatePanelView {
  if (progress) return progressPanel(progress);
  if (absent) return absencePanel(absent);
  if (!state) return absencePanel("silent");
  const wait = WAIT_TEXT.get(state.node && state.node.status);
  const shown = wait ? panel("grey", wait) : vpnOffPanel(state, ctx) ?? routePanel(state, ctx);
  return hasNet(state) ? shown : { ...shown, actions: [...shown.actions, "join"] };
}

function hasOtherExit(state: Snapshot): boolean {
  const peers = (state && state.peers) || [];
  const exits = (state && state.route && state.route.exits) || [];
  return exits.length > 0 || peers.some((p) => !p.self && p.exit === true);
}

// "invite" first — the invite as a separate card above the choice; otherwise it is in the row of small ones ("row").
export const ORDERS = new Map<OrderVariant, (state: Snapshot) => CardKey[]>([
  ["A", () => ["exit", "row"]],
  ["B", () => ["invite", "exit", "row"]],
  ["V", (state) => (hasOtherExit(state) ? ["exit", "row"] : ["invite", "exit", "row"])],
]);

export function cardOrder(state: Snapshot, variant: OrderVariant, multi = false): CardKey[] {
  if (multi) return ["nets", "exit", "row"];
  return (ORDERS.get(variant) || ORDERS.get("V")!)(state);
}

/** A network line on Home. */
export interface NetRowView {
  slot: string;
  title: string;
  summary: string;
  /** Under the ring: requests to confirm, or "no connection" without a state; empty otherwise. */
  hint: string;
  dot: "green" | "grey";
  admitting: number;
}

function netSummary(brief: NetBrief): string {
  return peersWhoText(brief.peers_online, brief.peers_total);
}

function tileHint(known: boolean, admitting: number): string {
  if (!known) return NETS_NO_CONNECTION;
  return admitting > 0 ? netsAdmittingTail(admitting).replace(/^ · /, "") : "";
}

// No slice yet (nothing to talk to) reads as "no connection".
export function netRowView(brief: NetBrief, slot: SlotSlice | undefined, title: string = netName([brief], brief.id)): NetRowView {
  const known = slot?.state != null;
  const base = known ? netSummary(brief) : NETS_NO_CONNECTION;
  const admitting = brief.members_admitting;
  return {
    slot: brief.id,
    title,
    summary: base + (known && admitting > 0 ? netsAdmittingTail(admitting) : ""),
    hint: tileHint(known, admitting),
    dot: known && brief.peers_online > 0 ? "green" : "grey",
    admitting,
  };
}

export interface StatusChip {
  slot: string;
  text: string;
  short: string;
}

// One chip per shown network that has requests to confirm; `shown` limits the nets to the visible slots.
export function statusChips(nets: NetBrief[], shown?: string[]): StatusChip[] {
  return nets
    .filter((n) => n.id_hex != null && n.members_admitting > 0 && (shown === undefined || shown.includes(n.id)))
    .map((n) => ({ slot: n.id, text: netsChipText(n.members_admitting, netName(nets, n.id)), short: netsChipShort(n.members_admitting, netName(nets, n.id)) }));
}
