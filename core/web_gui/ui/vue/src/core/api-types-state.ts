/* Node API types: enums, the `GET /api/state` snapshot, the `GET /api/log` log. Types only; the shared header and rules are in `api-types.ts`. */

import type { ExitIfaceInfo } from "./api-types-exit.ts";
import type { NetSite, OwnSite } from "./api-types-sites.ts";

// ---------------------------------------------------------------- shared enums

/** `node.status` (`NodeStatus`, `snapshot.rs`). */
type NodeStatus = "starting" | "online" | "offline" | "stopping";

/** Path to a member and the node's own path to the network (`PathKind`). */
export type PathKind = "direct" | "relay";

/** Domain check verdict (`VerdictKind`, snake_case). */
export type Verdict = "ok" | "dns_mismatch" | "network_blocked" | "site_geoblock" | "antibot" | "down";

/** `route.state` (`RouteMode`). */
type RouteMode = "direct" | "exit" | "unavailable";

/** `node.identity` and `node.identity_reason` (`ConfigState::identity`, `config_api/state.rs`). */
type Identity = "persistent" | "temporary";
type IdentityReason = "declined" | "file_preserved" | "file_problem";

/** State of the config file (`FileState::as_str`, `core/config/config_file/report.rs`). */
export type ConfigFileState = "ok" | "created" | "unreadable" | "invalid";

// ---------------------------------------------------------------- GET /api/state

/** The whole node snapshot, `GET /api/state` — docs/WEB-API.md §1.3. */
export interface NodeState {
  boot_id: string; // 8 hex characters, new on every process start
  now: number; // seconds since the node started, one decimal place
  config_rev: number;
  node: NodeRuntime;
  /** `null` — there is no network yet (first run) or the key did not parse. */
  network: NetworkInfo | null;
  members: MembersInfo;
  socks: SocksInfo;
  exit: ExitInfo;
  transport: TransportInfo;
  peers: PeerInfo[];
  domains: DomainInfo[];
  route: RouteState;
  ports: PortsInfo;
  log: LogSummary;
  /** Node page: access and the effective network filter. */
  web?: WebState;
  /** The tunnel mode; no key — the build has no tunnel. */
  tunnel?: TunnelInfo;
  /** Paths that are saved but not in effect yet; `"socks.ifaces"` — a restart is needed (`POST /api/actions/restart`). */
  restart_pending?: string[];
  notices?: Notice[];
}

/** Who decides whether a network is open: auto — automatic (on a router it closes the ISP network, private ones are open);
 *  list — the ifaces list (including `["*"]`); none — the "this computer only" mode or the side is off. */
export type NetBy = "auto" | "list" | "none";

/** One machine network in `node.networks`. */
export interface NetEntry {
  name: string;
  addrs: string[]; // IPv4 without a port; [] for a missing one
  default_route: boolean; // default route — on a router, the ISP network
  kind?: "tunnel" | "virtual"; // by name: a VPN tunnel or Docker/virtual machine; no key — an ordinary network
  present: boolean; // false — the name is in the list but there is no such interface on the machine now
  open: boolean;
  by: NetBy;
}

/** The `web` block of the snapshot. */
export interface WebState {
  access: "localhost" | "localnet";
  listening: "localhost" | "localnet"; // ≠ access — the listener is on the loopback until a restart
  ifaces: string[] | null; // effective filter: null — auto, ["*"] — all
  access_chosen: boolean; // false — the owner has not chosen the access yet
}

export interface NodeRuntime {
  status: NodeStatus;
  id: string; // short id
  id_full: string;
  uptime_sec: number;
  rss_kib: number;
  rss_peak_kib: number;
  /** Why the last start failed; `null` when it did not. */
  start_error: string | null;
  // The fields below are inserted by `apply_state_extras` (`routes/state.rs`) on top of the serde struct.
  version: string;
  web_addr: string; // "127.0.0.1:<port>"
  identity: Identity;
  /** `null` when `identity: "persistent"`. */
  identity_reason: IdentityReason | null;
  /** Joining by a `mesh-invite2-` invite: waiting or refused; `null` — not in progress. */
  invite_join?: InviteJoinInfo | null;
  /** Automatic mode found the router (forwarding is on, there is a second private network). The fields below are optional. */
  router?: boolean;
  /** The network of this request; `null` — the page is open on the machine itself. Do not clear the via_iface checkbox (otherwise 422). */
  via_iface?: string | null;
  /** `open`/`by` for the `networks_side` side; no loopback, tunnels and virtual ones come with `kind`. */
  networks?: NetEntry[];
  networks_side?: "socks" | "web" | "none"; // whose state is shown in `networks`
}

/** `node.invite_join`: state of joining by a single-use invite. */
export interface InviteJoinInfo {
  state: "waiting" | "refused";
  message: string;
  label: string | null;
  expires_unix: number;
}

/** `network` of the snapshot (`ConfigState::network_block`). */
export interface NetworkInfo {
  label: string | null; // key label; for a key without a label — null
  masked: string;
  id_hex: string;
  me_role?: NetRole;
  admins?: string[]; // full ids of the admins
  root?: string; // full id of the member who created the network
  can_invite?: boolean;
  can_remove?: boolean;
  can_set_admins?: boolean;
  can_delete_network?: boolean;
  can_leave?: boolean;
  excluded_by?: string | { id: string; name: string };
  excluded_reason?: string | null;
}

type NetRole = "admin" | "member";

/** A note the node keeps until the page acknowledges it (`POST /api/notices/ack`). */
export interface Notice {
  id: number;
  kind: "net_deleted";
  label: string | null;
  id_hex: string;
  by: string;
  by_name: string | null;
  at_unix: number;
}

interface MembersInfo {
  count: number;
  gossip_neighbors: number;
  me_excluded?: boolean; // this computer is no longer in the member list
  admitting?: number; // join requests that wait for this computer's confirmation
  me_pending?: boolean; // this computer waits for members to confirm it
  closed?: boolean; // an admin has closed the network to new members
  admission_refused?: boolean; // the members turned this computer down
}

export type TunnelStatus = "off" | "starting" | "on" | "error" | "needs_repair";

/** `tunnel` of `GET /api/state`: `enabled` is what the user asked for, `status` is what came out of it. */
export interface TunnelInfo {
  enabled: boolean;
  status: TunnelStatus;
  iface: string | null;
  error: string | null;
  /** Why the service refused the apps list or strictness while the VPN is off; `null` when it took them. */
  hold_error?: string | null;
}

export interface SocksInfo {
  enabled: boolean;
  listen: string | null; // address for this machine (`127.0.0.1:port`), including one set by a flag
  access?: "localhost" | "localnet"; // `socks.access`
  lan?: { addr: string; iface: string }[]; // addresses for other devices on the network; [] — the proxy is closed to the network
  ifaces?: string[] | null; // effective filter: null — auto, ["*"] — all; the saved one — GET /api/config
  strict?: boolean; // `socks.strict`: how the PAC answers now — true: no direct fallback; absent — false
  pac_url: string | null; // PAC address on the proxy port ("http://127.0.0.1:1080/proxy.pac"); null — the proxy is off
}

/** Why an exit refuses new connections; an unknown word from a newer node reads as `other`. */
export type OverloadReason = "limit" | "share" | "memory" | "other";

/** The member's own count of connections an exit turned away: over the last two minutes. */
export interface TurnedAway {
  refused: number;
  attempts: number;
}

/** One member of this network that was turned away in the last 10 minutes. */
export interface ExitLoadMember {
  id_full: string;
  admitted: number;
  refused: number;
}

export interface ExitLoad {
  streams: number;
  limit: number;
  limit_auto: number;
  overloaded: OverloadReason | null;
  admitted: number;
  refused: number;
  members: ExitLoadMember[];
  elsewhere_refused: number;
}

interface ExitInfo {
  enabled: boolean;
  domains: number;
  /** Full ids of the members going to the internet through this node; `[]` — nobody. */
  clients: string[];
  /** Load of this node as an exit; `null` or no key — the exit of this network is off. */
  load?: ExitLoad | null;
  /** The interface exit traffic is bound to; `null` or no key — any network. */
  interface?: ExitIfaceInfo | null;
}

export interface TransportInfo {
  self_path: PathKind | null;
  relay: RelayInfo;
  dht: DhtInfo;
  record: RecordInfo;
  self_addresses: string[]; // "<id>@<address>" — the same as GET /api/peer-addresses
}

interface RelayInfo {
  /** This node's relay carries a pair of other members right now. */
  serving: boolean;
}

export interface DhtInfo {
  joined: boolean;
  nodes: number;
  last_publish_sec: number | null;
}

export interface RecordInfo {
  published: boolean;
  ttl_sec: number;
  /** Seconds since the last read of the record from HyperDHT; `null` — not read. */
  read_sec: number | null;
}

export interface PeerInfo {
  role?: NetRole; // absent — a regular member
  id: string;
  id_full: string;
  name: string | null;
  self: boolean;
  online: boolean;
  path: PathKind | null; // null — no path, or it is ourselves
  rtt_ms: number | null;
  exit: boolean | null; // null — unknown
  country: string | null; // not described in the §1.3 prose, present in the code's `PeerInfo`
  version: string | null; // version of the member's program; null — not announced
  checked: number;
  stale: boolean;
  last_seen_sec: number;
  /** The reason the member announced an overload (record accepted); no key or `null` — not overloaded. */
  overloaded?: OverloadReason | null;
  /** Bytes through the exit over the last 7 days: our traffic through the peer / the peer's through us. */
  through_peer_bytes?: number;
  through_us_bytes?: number;
}

export interface DomainInfo {
  name: string;
  /** The key is the member's short id; `null` — there is no record from them. */
  checks: Record<string, CheckInfo | null>;
  checking: boolean;
  /** A check through a member's exit is running; absent = `false`. */
  checking_exits?: boolean;
}

export interface CheckInfo {
  verdict: Verdict;
  reason: string;
  dns_ms: number;
  tcp_ms: number;
  tls_ms: number;
  http_ms: number;
  status: number; // HTTP code, 0 — it did not reach HTTP
  bytes: number;
  stalled: boolean;
  age_sec: number;
}

export interface RouteState {
  state: RouteMode;
  country: string | null; // `route.country`: two capital letters
  // `route.exits` in config order, then the member that `country` picked (`by_country`)
  exits: ChosenExit[];
}

export interface ChosenExit {
  id: string;
  id_full: string;
  name: string | null;
  online: boolean;
  exit: boolean | null;
  country: string | null; // not described in the §1.3 prose, present in the code's `ChosenExit`
  by_country: boolean; // `route.country` picked this member, not the person
  active: boolean; // true for at most one
  removed?: boolean; // the exit is no longer in the network
  overloaded?: OverloadReason | null; // the exit announced an overload
  turned_away?: TurnedAway | null; // the local count of refusals over two minutes
  busy?: boolean; // `overloaded != null || turned_away != null`
}

interface PortsInfo {
  published: OwnPort[];
  network: NetPort[];
  own_sites: OwnSite[]; // the site names this node shares
  network_sites: NetSite[]; // the site names of other nodes that this node may use, and the names it uses already
}

/** Transport of a published port. */
export type PortProto = "tcp" | "udp";

/** Own publication; `local` — whether the local port answered. */
export interface OwnPort {
  port: number;
  proto: PortProto;
  name: string;
  local: "unknown" | "ok" | "refused"; // a String in the code, the values come from the `OwnPort` comment
  device: string | null; // "address:port" behind a shared device; null for a port of this node
}

/** Port of another node. `published: false` — opened here, and there is no valid "all" record. */
export interface NetPort {
  node: string; // full id
  node_name: string | null;
  online: boolean;
  port: number;
  proto: PortProto;
  name: string;
  published: boolean;
  opened: OpenedPort | null;
  web_url: string | null; // link at the member's mesh address; null while the port is not shared with this node or there is no proxy
}

interface OpenedPort {
  local: number;
  state: "binding" | "listening" | "bind_failed"; // a String in the code, the values come from the `OpenedInfo` comment
  error: string | null;
  last_error: "offline" | "not_opened" | "no_service" | "timed_out" | "failed" | null; // why the member side could not be reached
}

export interface LogSummary {
  tags: string[];
  ring_lines: number;
  first_seq: number;
  last_seq: number;
  tail: LogLine[]; // at most the last 6 lines
}

export interface LogLine {
  seq: number;
  t: number; // seconds since start, one decimal place
  tag: string;
  text: string; // without the timestamp and the tag
  net?: string; // slot id the line belongs to; absent for process-wide lines
}

// ---------------------------------------------------------------- GET /api/log

/** Log page, `GET /api/log?after=&limit=` — docs/WEB-API.md §1.4.
 * `GET /api/log/download` returns `text/plain`, not JSON (§1.5). */
export interface LogResponse {
  boot_id: string;
  first_seq: number;
  last_seq: number;
  gap: boolean; // true — part of the lines after `after` has already been pushed out of the ring
  lines: LogLine[];
}
