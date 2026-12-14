/* Actions of the card "Sites shared with you": "Use" and "Stop using". The list `ports.used_sites` of the network of the page is
 * edited by the pure functions of `net-sites-view.ts` and saved by the saver of the page. A refusal and a note stay at the row. */

import { ref } from "vue";
import type { Ref } from "vue";
import type { NetSite, UsedSiteConfig } from "../core/api-types.ts";
import type { Store } from "../core/store.ts";
import { netConfig, stateOf } from "../core/slots.ts";
import type { DialogSpec } from "../members/dialog-specs.ts";
import type { PortsSaver } from "./use-ports-save.ts";
import { configPorts } from "./ports-view.ts";
import { netSiteKey, useDialogSpec, usedAfterStop, usedAfterUse } from "./net-sites-view.ts";
import { SITES_RESTART_BROWSER } from "./sites-texts.ts";

type Texts = Ref<Record<string, string>>;
export type Ask = (spec: DialogSpec) => Promise<boolean>;

interface NetSitesActions {
  /** The refusal of the node by the row key (`netSiteKey`). */
  errors: Texts;
  /** The note after a successful "Use" by the row key. */
  notes: Texts;
  use: (row: NetSite, ask: Ask) => Promise<boolean>;
  stopUsing: (row: NetSite) => Promise<boolean>;
}

// `slot` — the network the list belongs to (read when an action starts); `saver` — the one of the page.
export function useNetSites(store: Store, slot: () => string, saver: PortsSaver): NetSitesActions {
  const errors: Texts = ref({});
  const notes: Texts = ref({});
  const used = (): UsedSiteConfig[] => configPorts(netConfig(store, slot()), "used_sites");
  const rows = (): NetSite[] => stateOf(store, slot())?.ports?.network_sites ?? [];

  // Sets or clears the text of one row; "" removes the key.
  function put(texts: Texts, key: string, text: string): void {
    const { [key]: _old, ...rest } = texts.value;
    texts.value = text ? { ...rest, [key]: text } : rest;
  }

  // The write of the whole list. A busy saver runs nothing and leaves the row as it is.
  async function write(row: NetSite, list: UsedSiteConfig[]): Promise<boolean> {
    const refusal = ref("");
    const ok = await saver.save({ "ports.used_sites": list }, refusal, null);
    if (ok || refusal.value) put(errors, netSiteKey(row), refusal.value);
    return ok;
  }

  // The question comes first; no answer "yes" — no request.
  async function use(row: NetSite, ask: Ask): Promise<boolean> {
    if (saver.saving.value) return false;
    if (!(await ask(useDialogSpec(row, rows(), used())))) return false;
    const ok = await write(row, usedAfterUse(used(), row.node, row.name));
    if (ok) put(notes, netSiteKey(row), SITES_RESTART_BROWSER);
    return ok;
  }

  async function stopUsing(row: NetSite): Promise<boolean> {
    const ok = await write(row, usedAfterStop(used(), row.node, row.name));
    if (ok) put(notes, netSiteKey(row), "");
    return ok;
  }

  return { errors, notes, use, stopUsing };
}
