/* Pure logic of the card "Sites I share": the cleaning of a name, the ports of the form, the edits of the list
 * `ports.sites`. Every edit returns the changes of one request, or the text of the error. */

import type { OwnSite, PeerInfo, SiteConfig } from "../core/api-types.ts";
import type { ConfigChanges } from "../core/save-config.ts";
import { audienceText, inRange } from "./ports-view.ts";
import { SITES_AUDIENCE_ERROR, SITES_NAME_ERROR, SITES_PORTS_ERROR, SITES_STATE_TEXT, SITES_STATE_UNKNOWN, sitesNotSharedText, sitesTakenText } from "./sites-texts.ts";

/** "All members", the ids of the chosen members, or `null` when nothing is chosen yet. */
export type SiteAudience = "all" | string[] | null;
export interface SiteInput {
  name: unknown;
  ports: unknown;
  audience: SiteAudience;
}
export type SitesResult = { changes: ConfigChanges; error?: undefined } | { error: string; changes?: undefined };

const MAX_SITE_PORTS = 16;
const KEY = "ports.sites";

// The name as the node keeps it: no spaces around, lower case, no dot at the end.
export function cleanSiteName(raw: unknown): string {
  return String(raw ?? "").trim().toLowerCase().replace(/\.$/, "");
}

// The ports of the field: comma or space between them, a repeat is dropped. Not valid — `null`.
export function parseSitePorts(raw: unknown): number[] | null {
  const words = String(raw ?? "").split(/[,\s]+/).filter(Boolean);
  const unique = Array.from(new Set(words.map((w) => (/^\d+$/.test(w) ? Number(w) : NaN))));
  return unique.length >= 1 && unique.length <= MAX_SITE_PORTS && unique.every(inRange) ? unique : null;
}

const chosen = (audience: SiteAudience): audience is "all" | string[] => audience === "all" || (audience !== null && audience.length > 0);

// The first fault of the ports and the audience, or "".
function inputError(input: SiteInput): string {
  if (parseSitePorts(input.ports) === null) return SITES_PORTS_ERROR;
  return chosen(input.audience) ? "" : SITES_AUDIENCE_ERROR;
}

export function sitesAfterAdd(list: SiteConfig[], input: SiteInput): SitesResult {
  const name = cleanSiteName(input.name);
  if (!name) return { error: SITES_NAME_ERROR };
  if (list.some((s) => s.name === name)) return { error: sitesTakenText(name) };
  const error = inputError(input);
  if (error) return { error };
  return { changes: { [KEY]: list.concat([{ name, ports: parseSitePorts(input.ports) ?? [], for: input.audience as "all" | string[] }]) } };
}

// Only the ports and the audience change; the name is the key.
export function sitesAfterEdit(list: SiteConfig[], input: SiteInput): SitesResult {
  const name = cleanSiteName(input.name);
  if (!list.some((s) => s.name === name)) return { error: sitesNotSharedText(name) };
  const error = inputError(input);
  if (error) return { error };
  const next = { ports: parseSitePorts(input.ports) ?? [], for: input.audience as "all" | string[] };
  return { changes: { [KEY]: list.map((s) => (s.name === name ? { ...s, ...next } : s)) } };
}

export function sitesAfterRemove(list: SiteConfig[], name: string): ConfigChanges {
  return { [KEY]: list.filter((s) => s.name !== name) };
}

// The text of the column "Last check"; an unknown value reads as "not checked yet".
export function siteStateText(state: string): string {
  return SITES_STATE_TEXT[state] ?? SITES_STATE_UNKNOWN;
}

/** The rows of the card: the state of the node (`own_sites`); the audience comes from the config entry of the same name. */
export interface OwnSiteItem {
  row: OwnSite;
  entry: SiteConfig | undefined;
  audience: string;
}

export function ownSiteItems(rows: OwnSite[] | undefined, list: SiteConfig[], peers: PeerInfo[]): OwnSiteItem[] {
  return (rows ?? []).map((row) => {
    const entry = list.find((s) => s.name === row.name);
    return { row, entry, audience: audienceText(entry, peers) };
  });
}

// "443, 80" for the field and the cells.
export const portsLine = (ports: number[]): string => ports.join(", ");
