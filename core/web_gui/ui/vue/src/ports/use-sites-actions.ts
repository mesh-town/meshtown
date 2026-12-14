/* Actions of the card "Sites I share": share, edit and stop sharing a site name. The list `ports.sites` is edited by the
 * pure functions of `sites-view.ts` and saved by the saver of the page; the result stays with the form until the next edit. */

import { ref } from "vue";
import type { Ref } from "vue";
import type { Store } from "../core/store.ts";
import { netConfig } from "../core/slots.ts";
import type { ExitSaveStatus } from "../core/exit-via.ts";
import type { PortsSaver } from "./use-ports-save.ts";
import { configPorts } from "./ports-view.ts";
import { sitesAfterAdd, sitesAfterEdit, sitesAfterRemove } from "./sites-view.ts";
import type { SiteInput, SitesResult } from "./sites-view.ts";

interface SitesActions {
  status: Ref<ExitSaveStatus>;
  addError: Ref<string>;
  editError: Ref<string>;
  share: (input: SiteInput) => Promise<boolean>;
  edit: (input: SiteInput) => Promise<boolean>;
  stopSharing: (name: string) => Promise<boolean>;
  /** Clears the old result before an editor opens. */
  clearResult: () => void;
}

// `slot` — the network the list belongs to (read when an action starts); `saver` — the one of the page.
export function useSitesActions(store: Store, slot: () => string, saver: PortsSaver): SitesActions {
  const status = ref<ExitSaveStatus>({ text: "", cls: "" });
  const addError = ref<string>("");
  const editError = ref<string>("");
  const list = () => configPorts(netConfig(store, slot()), "sites");

  // A validation error goes to `target` and nothing is sent; the node's refusal goes there too.
  async function write(res: SitesResult, target: Ref<string>): Promise<boolean> {
    target.value = res.error || "";
    return res.changes ? saver.save(res.changes, target, status) : false;
  }

  // Success — true (the form is cleared). The result of the previous action is cleared first.
  async function share(input: SiteInput): Promise<boolean> {
    if (saver.saving.value) return false;
    status.value = { text: "", cls: "" };
    return write(sitesAfterAdd(list(), input), addError);
  }

  async function edit(input: SiteInput): Promise<boolean> {
    if (saver.saving.value) return false;
    return write(sitesAfterEdit(list(), input), editError);
  }

  const stopSharing = (name: string): Promise<boolean> => saver.save(sitesAfterRemove(list(), name), undefined, status);
  const clearResult = (): void => {
    editError.value = "";
    status.value = { text: "", cls: "" };
  };

  return { status, addError, editError, share, edit, stopSharing, clearResult };
}
