/* Pure logic of the card "Sites shared with you": the edits of the list `ports.used_sites`, the text of a refusal,
 * the confirmation of "Use" and the check of one name used in two towns. */

import type { NetSite, UsedSiteConfig } from "../core/api-types.ts";
import { netName, stateOf, visibleSlots } from "../core/slots.ts";
import type { Store } from "../core/store.ts";
import type { DialogSpec } from "../members/dialog-specs.ts";
import { nodeLabel, shortId } from "./ports-view.ts";
import { portsNodeLabelText } from "./ports-texts.ts";
import { SITES_LAST_TRY, SITES_REFUSAL_TEXT, SITES_USE, sitesReplaceText, sitesTwoTownsText, sitesUseBodyText, sitesUseTitleText } from "./sites-texts.ts";

export interface NetSiteItem {
  slot: string;
  row: NetSite;
}

// The key of a row: one host shares one name once.
export const netSiteKey = (r: Pick<NetSite, "node" | "name">): string => r.node + "/" + r.name;

/** The rows of one network (`network_sites`); an older node has none. */
export function netSiteItems(store: Store, slot: string): NetSiteItem[] {
  return (stateOf(store, slot)?.ports?.network_sites ?? []).map((row) => ({ slot, row }));
}

// "Use": a name is used through one host, so every other record of the name goes out and the pair goes in.
export function usedAfterUse(list: UsedSiteConfig[], node: string, name: string): UsedSiteConfig[] {
  return list.filter((u) => u.name !== name).concat([{ node, name }]);
}

// "Stop using": only the pair of this name and this host goes out.
export function usedAfterStop(list: UsedSiteConfig[], node: string, name: string): UsedSiteConfig[] {
  return list.filter((u) => !(u.name === name && u.node === node));
}

// The host that holds the name now when it is not `node`, or `null`.
function otherHost(list: UsedSiteConfig[], node: string, name: string): string | null {
  return list.find((u) => u.name === name && u.node !== node)?.node ?? null;
}

function hostLabel(rows: NetSite[], node: string): string {
  const known = rows.find((r) => r.node === node);
  return known ? nodeLabel(known) : portsNodeLabelText(shortId(node));
}

/** The question before "Use". When another member holds the name, a second line says it is replaced. */
export function useDialogSpec(row: NetSite, rows: NetSite[], list: UsedSiteConfig[]): DialogSpec {
  const other = otherHost(list, row.node, row.name);
  const body = [sitesUseBodyText(row.name, nodeLabel(row))].concat(other === null ? [] : [sitesReplaceText(hostLabel(rows, other))]);
  return { title: sitesUseTitleText(row.name), body, action: SITES_USE, danger: false };
}

// "Last try: …" for the reason of the last refusal; nothing when there is none. A reason this page does not know reads as a failed connection.
export function refusalText(reason: string | null | undefined): string {
  if (!reason) return "";
  return SITES_LAST_TRY + (SITES_REFUSAL_TEXT[reason] ?? SITES_REFUSAL_TEXT.failed);
}

// The name of another town of this node that uses the same name now, or `null`.
function otherTown(store: Store, slot: string, name: string): string | null {
  const used = (s: string): boolean => (stateOf(store, s)?.ports?.network_sites ?? []).some((r) => r.used && r.name === name);
  const town = visibleSlots(store.nets, store.slots).find((s) => s !== slot && used(s));
  return town === undefined ? null : netName(store.nets, town);
}

/** The warning of a used name that another town uses too; "" when it does not. */
export function twoTownsText(store: Store, slot: string, row: NetSite): string {
  const town = row.used ? otherTown(store, slot, row.name) : null;
  return town === null ? "" : sitesTwoTownsText(row.name, town);
}
