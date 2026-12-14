/* Saving on the "Shared services (ports)" page: one request at a time for the whole page. The ports and the sites of
 * the page save through one saver, so two of their actions never run together. */

import { ref } from "vue";
import type { Ref } from "vue";
import type { Store } from "../core/store.ts";
import { notifyChanged } from "../core/bridge.ts";
import { fieldErrorText, saveConfigFields, saveSlotFields } from "../core/save-config.ts";
import type { ConfigChanges, SaveDeps } from "../core/save-config.ts";
import type { ExitSaveStatus } from "../core/exit-via.ts";
import { CORE_SAVED } from "../core/core-texts.ts";

// The node snapshot is rebuilt once a second: the second poll after saving catches the fresh one.
const SNAPSHOT_SETTLE_MS = 1200;

/** `deps` — as in `saveConfigFields`, plus `setTimer` to be replaced in tests. */
export type PortsDeps = SaveDeps & { setTimer?: (fn: () => void, ms: number) => unknown };

export interface PortsSaver {
  saveStatus: Ref<ExitSaveStatus>;
  /** A save is in progress: the buttons are `disabled`. */
  saving: Ref<boolean>;
  /** Writes `changes` to the network of the page; a refusal goes to `refusal` when the caller shows it elsewhere.
   * The result goes to `status` (the shared `saveStatus` by default); `null` — the caller shows no status. */
  save: (changes: ConfigChanges, refusal?: Ref<string>, status?: Ref<ExitSaveStatus> | null) => Promise<boolean>;
  /** Runs `job` when nothing else saves; busy — false, `job` does not run. The flag is also cleared on an exception. */
  exclusive: (job: () => Promise<boolean>) => Promise<boolean>;
  /** Polls the node state at once and once more when the snapshot has had time to update. */
  refreshState: () => void;
}

function defaultBusTarget(): EventTarget | undefined {
  return typeof document === "undefined" ? undefined : document;
}

// `slot` — the network the lists belong to (read when an action starts).
export function usePortsSave(store: Store, slot: () => string, deps?: PortsDeps): PortsSaver {
  const saveStatus = ref<ExitSaveStatus>({ text: "", cls: "" });
  // A second action does not start meanwhile, otherwise its list would be built from a stale store and overwrite the previous edit.
  const saving = ref<boolean>(false);

  function notifyState(): void {
    const target = (deps && deps.busTarget) || defaultBusTarget();
    if (target) notifyChanged(target, "state");
  }

  function refreshState(): void {
    const setTimer = (deps && deps.setTimer) || ((fn: () => void, ms: number) => setTimeout(fn, ms));
    notifyState();
    setTimer(notifyState, SNAPSHOT_SETTLE_MS);
  }

  // A refusal goes to `refusal` when the caller shows it elsewhere; the rest goes to `status`.
  async function doSave(changes: ConfigChanges, refusal?: Ref<string>, status: Ref<ExitSaveStatus> | null = saveStatus): Promise<boolean> {
    const net = slot();
    const res = net === "main" ? await saveConfigFields(store, changes, deps) : await saveSlotFields(store, net, changes, deps);
    const text = res.ok ? CORE_SAVED : fieldErrorText(res.error, changes);
    if (!res.ok && refusal) refusal.value = text;
    else if (status) status.value = { text, cls: res.ok ? "saved" : "field-error-text" };
    // The rows of "My published ports" and "Town ports" come from the state: we ask the bridge to poll at once and once more a bit later.
    if (res.ok) refreshState();
    return res.ok;
  }

  async function exclusive(job: () => Promise<boolean>): Promise<boolean> {
    if (saving.value) return false;
    saving.value = true;
    try {
      return await job();
    } finally {
      saving.value = false;
    }
  }

  const save = (changes: ConfigChanges, refusal?: Ref<string>, status?: Ref<ExitSaveStatus> | null): Promise<boolean> => exclusive(() => doSave(changes, refusal, status));

  return { saveStatus, saving, save, exclusive, refreshState };
}
