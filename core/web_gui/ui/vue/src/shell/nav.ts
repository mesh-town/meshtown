/* Navigation: seven sections, tab order and the address hash. */

import { STEP_IDS } from "../home/wizard/wizard-steps.ts";
import type { StepId } from "../home/wizard/wizard-steps.ts";
import type { NetSub } from "./net-subs.ts";
import { SHELL_TAB_ABOUT, SHELL_TAB_APPS, SHELL_TAB_DOMAINS, SHELL_TAB_HOME, SHELL_TAB_NETWORK, SHELL_TAB_PEERS, SHELL_TAB_SETTINGS } from "./shell-texts.ts";

export type SectionId = "home" | "peers" | "apps" | "domains" | "network" | "settings" | "about";
interface SectionView {
  id: SectionId;
  tab: string;
  title: string | null;
}

export const SECTION_VIEWS: SectionView[] = [
  { id: "home", tab: SHELL_TAB_HOME, title: null },
  { id: "peers", tab: SHELL_TAB_PEERS, title: SHELL_TAB_PEERS },
  { id: "apps", tab: SHELL_TAB_APPS, title: SHELL_TAB_APPS },
  { id: "domains", tab: SHELL_TAB_DOMAINS, title: SHELL_TAB_DOMAINS },
  { id: "network", tab: SHELL_TAB_NETWORK, title: SHELL_TAB_NETWORK },
  { id: "settings", tab: SHELL_TAB_SETTINGS, title: SHELL_TAB_SETTINGS },
  { id: "about", tab: SHELL_TAB_ABOUT, title: SHELL_TAB_ABOUT },
];

// Sections the phone app does not show.
const APP_HIDDEN: SectionId[] = ["apps", "domains", "network"];

// Without the VPN on this build (`tunnel.available` false) there is no Apps tab either.
export const sectionViews = (inApp: boolean, tunnel = true): SectionView[] =>
  SECTION_VIEWS.filter((v) => !(inApp && APP_HIDDEN.includes(v.id)) && (tunnel || v.id !== "apps"));

// Section identifiers in tab order.
export const SECTIONS: SectionId[] = SECTION_VIEWS.map((v) => v.id);

// A section by the address hash or `null`.
export function parseHash(hash: string | null | undefined): SectionId | null {
  const h = (hash || "").replace(/^#/, "");
  if (h.startsWith("peers/")) return "peers";
  if (h.startsWith("home/")) return "home";
  if (h === "log") return "network";
  return SECTIONS.find((id) => id === h) ?? null;
}

// The wizard step named by `#home/<step>`; an unknown name or another address — `null`.
export function homeStep(hash: string | null | undefined): StepId | null {
  const m = /^home\/([a-z]+)$/.exec((hash || "").replace(/^#/, ""));
  return STEP_IDS.find((id) => id === m?.[1]) ?? null;
}

// The address hash of the Home section with an optional wizard step.
export const homeHash = (step: StepId | null = null): string => (step === null ? "#home" : `#home/${step}`);

const PEERS_TAIL = /^peers\/(?:(add)|(main|[a-z2-7]{6})(?:\/(?:members|services|device))?)$/;

// The tab named by `#peers/<tab>[/<sub>]`: `main`, a six-character slot id or `add`; anything else — `null`.
export function peersTail(hash: string | null | undefined): string | null {
  const m = PEERS_TAIL.exec((hash || "").replace(/^#/, ""));
  return m ? (m[1] ?? m[2]) : null;
}

// The address hash of the Peers section with a tab and a sub-tab; no tab — the bare section, "members" writes no tail.
export function peersHash(tab: string | null, sub: NetSub = "members"): string {
  if (tab === null) return "#peers";
  return sub === "members" || tab === "add" ? `#peers/${tab}` : `#peers/${tab}/${sub}`;
}

// The tab to show: "add" always stands; a wanted visible slot; otherwise the first visible one.
export function pickPeersTab(wanted: string | null, visible: string[]): string | null {
  if (wanted === "add") return "add";
  if (wanted !== null && visible.includes(wanted)) return wanted;
  return visible[0] ?? null;
}

// The section to open for an address hash: unknown and, in the phone app, hidden sections fall back to Home.
export function openableSection(hash: string | null | undefined, inApp: boolean, tunnel = true): SectionId {
  const id = parseHash(hash);
  return sectionViews(inApp, tunnel).find((v) => v.id === id)?.id ?? "home";
}

// Sections that live under the "More" menu on a narrow screen.
export const NARROW_MORE: SectionId[] = ["network", "about"];

// Splits the tab list into the ordinary tabs and the ones under "More". In the phone app the menu stays empty: About is a tab.
export function splitTabs(views: SectionView[], inApp = false): { main: SectionView[]; more: SectionView[] } {
  if (inApp) return { main: views, more: [] };
  return {
    main: views.filter((v) => !NARROW_MORE.includes(v.id)),
    more: views.filter((v) => NARROW_MORE.includes(v.id)),
  };
}

// The tab text and heading of a section.
export const viewTab = (v: SectionView): string => v.tab;
export const viewTitle = (v: SectionView): string | null => v.title;

export type DiagTab = "status" | "log";

// The Diagnostics tab for an address hash: the old `#log` address opens the Log tab.
export const diagTabOf = (hash: string | null | undefined): DiagTab => ((hash || "").replace(/^#/, "") === "log" ? "log" : "status");

// The address hash that opens a Diagnostics tab.
export const diagHash = (tab: DiagTab): string => (tab === "log" ? "#log" : "#network");
