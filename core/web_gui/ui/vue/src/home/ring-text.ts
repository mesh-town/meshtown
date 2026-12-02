/* Ring texts: the center, the legend, the ring tooltip. */

import type { PanelLevel } from "./home-view.ts";
import type { RingRole } from "./ring-config.ts";
import { roleGroups } from "./ring-members.ts";
import type { RingMember } from "./ring-members.ts";
import { busyLegendText } from "./exit-busy-texts.ts";
import {
  HOME_LINK_ONLINE, HOME_RING_ALONE, HOME_RING_NO_NET, ringCenterMainText, ringClientGroupText, ringMembersOnlineText, ringViaGroupText, ringViaLegendText,
  TIP_EXIT_BUSY, TIP_EXIT_NONE, TIP_EXIT_RELAYED, TIP_NO_MEMBERS, tipExitLine, tipListLine,
} from "./home-flow-texts.ts";

export interface RingCenter {
  main: string;
  sub: string;
}
export interface RingLegendItem {
  role: RingRole;
  text: string;
  /** The legend dot is hollow: the path goes through another member. */
  relayed: boolean;
  /** The exit is overloaded: the legend dot is orange. */
  busy?: true;
}

export function ringCenter(members: RingMember[], level: PanelLevel): RingCenter {
  if (members.length > 0) return { main: ringCenterMainText(members.filter((m) => m.role !== "offline").length, members.length), sub: HOME_LINK_ONLINE };
  return { main: level === "green" ? HOME_RING_ALONE : HOME_RING_NO_NET, sub: "" };
}

/** Bucket of the center line length: s — up to 6 chars ("2 of 2"), m — 7–8, l — 9 and more ("999 of 999"). */
export function ringLenBucket(main: string): "s" | "m" | "l" {
  if (main.length <= 6) return "s";
  return main.length <= 8 ? "m" : "l";
}

const isBusyVia = (list: RingMember[]): boolean => list[0].busy === true;

function legendOf(role: RingRole, list: RingMember[], relayed: boolean): string {
  if (role === "client") return ringClientGroupText(list.length);
  if (role === "via" && isBusyVia(list)) return busyLegendText(list[0].label, relayed);
  return role === "via" && list.length === 1 ? ringViaLegendText(list[0].label, relayed) : ringViaGroupText(list.length);
}

/** Exit and client lines by group, then one "N of M members online" line (the online and offline roles together). */
export function ringLegend(members: RingMember[]): RingLegendItem[] {
  const special = roleGroups(members).filter((g) => g.role === "via" || g.role === "client");
  const items = special.map((g): RingLegendItem => ({ role: g.role, text: legendOf(g.role, g.list, g.relayed), relayed: g.relayed, ...(g.role === "via" && isBusyVia(g.list) ? { busy: true as const } : {}) }));
  const online = members.filter((m) => m.role !== "offline").length;
  if (members.length === 0) return items;
  return [...items, { role: "online", text: ringMembersOnlineText(online, members.length), relayed: false }];
}

const MAX_NAMES = 5;

function namesText(list: RingMember[]): string {
  const names = list.slice(0, MAX_NAMES).map((m) => m.label).join(", ");
  return list.length > MAX_NAMES ? `${names} and ${list.length - MAX_NAMES} more` : names;
}

function exitLine(via: RingMember[]): string {
  if (via.length === 0) return TIP_EXIT_NONE;
  const notes = [via[0].relayed ? TIP_EXIT_RELAYED : "", via[0].busy ? TIP_EXIT_BUSY : ""].join("");
  return tipExitLine(namesText(via), notes);
}

/** The tooltip of the whole ring: who is the exit and who is in the town, by name. One line per non-empty group. */
export function ringTooltip(members: RingMember[]): string {
  if (members.length === 0) return TIP_NO_MEMBERS;
  const by = (role: RingRole): RingMember[] => members.filter((m) => m.role === role);
  const lines = [exitLine(by("via"))];
  if (by("client").length > 0) lines.push(tipListLine("client", namesText(by("client"))));
  if (by("online").length > 0) lines.push(tipListLine("online", namesText(by("online"))));
  if (by("offline").length > 0) lines.push(tipListLine("offline", namesText(by("offline"))));
  return lines.join("\n");
}
