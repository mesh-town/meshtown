/* Actions of the "Shared services (ports)" section: publish, unpublish, "Open" and "Close". The list is edited by the pure
 * functions of `ports-view.ts`, saved by `saveConfigFields`; the result stays with the form until the next edit. */

import { ref } from "vue";
import type { Ref } from "vue";
import type { Store } from "../core/store.ts";
import { fieldErrorText, saveSlotFields } from "../core/save-config.ts";
import { netConfig } from "../core/slots.ts";
import type { ExitSaveStatus } from "../core/exit-via.ts";
import { CORE_SAVED } from "../core/core-texts.ts";
import { usePortsSave } from "./use-ports-save.ts";
import type { PortsDeps, PortsSaver } from "./use-ports-save.ts";
import type { PortsConfigKey, PortsConfigLists } from "./ports-view.ts";
import { configPorts, netRowKey, openedAfterClose, openedAfterOpen, takenLocals } from "./ports-view.ts";
import type { PortLists } from "./ports-devices.ts";
import { listsAfterAdd, listsAfterEdit, listsAfterRemove } from "./ports-devices.ts";
import type { PortProto } from "../core/api-types.ts";

/** "All members" or the ids of the chosen members. */
export type PortAudience = "all" | string[];

interface PortsActions {
  saveStatus: Ref<ExitSaveStatus>;
  addError: Ref<string>;
  editError: Ref<string>;
  saving: Ref<boolean>;
  /** Refusals of "Open" and "Close" by the row key (`netRowKey`). */
  openErrors: Ref<Record<string, string>>;
  publish: (portValue: unknown, nameValue: unknown, audience?: PortAudience, proto?: PortProto | "both", address?: string | null) => Promise<boolean>;
  edit: (port: number, nameValue: unknown, audience: PortAudience, proto?: PortProto, address?: string | null) => Promise<boolean>;
  unpublish: (port: number, proto?: PortProto) => Promise<boolean>;
  openNetPort: (slot: string, node: string, port: number, local?: unknown, proto?: PortProto) => Promise<boolean>;
  closeNetPort: (slot: string, node: string, port: number, proto?: PortProto) => Promise<boolean>;
}

// `slot` — the network the lists belong to (read when an action starts); `deps` — as in `saveConfigFields`
// (`{ api, busTarget }`); in tests a fake `api`. `saver` — the saver of the page when the sites share it: one busy flag.
export function usePortsActions(store: Store, slot: () => string, deps?: PortsDeps, saver: PortsSaver = usePortsSave(store, slot, deps)): PortsActions {
  const { saveStatus, saving, save, exclusive, refreshState } = saver;
  const addError = ref<string>("");
  const editError = ref<string>("");
  const openErrors = ref<Record<string, string>>({});

  // The list from the store is a reactive proxy; `saveConfigFields` unwraps the proxy itself (`deepRaw`),
  // so a plain array goes into the request.
  function current<K extends PortsConfigKey>(key: K): PortsConfigLists[K] {
    return configPorts(netConfig(store, slot()), key);
  }

  // The two lists of the page: a port of this computer and a device.
  const lists = (): PortLists => ({ published: current("published"), devices: current("devices") });

  // Success — true (the form is cleared); a validation error — the text in `addError`, no request.
  // `address` — the device to share instead of this computer; the refusal of its address stays at the form.
  async function publish(portValue: unknown, nameValue: unknown, audience: PortAudience = "all", proto: PortProto | "both" = "tcp", address: string | null = null): Promise<boolean> {
    if (saving.value) return false;
    const name = String(nameValue ?? "").trim();
    const res = listsAfterAdd(lists(), { port: portValue, name, audience, proto, address });
    addError.value = res.error || "";
    if (!res.changes) return false;
    return save(res.changes, address === null ? undefined : addError);
  }

  // Editing the name, "shared with" and the device: a validation error — the text in `editError`, no request.
  async function edit(port: number, nameValue: unknown, audience: PortAudience, proto: PortProto = "tcp", address: string | null = null): Promise<boolean> {
    if (saving.value) return false;
    const name = String(nameValue ?? "").trim();
    const res = listsAfterEdit(lists(), { port, proto, name, audience, address });
    editError.value = res.error || "";
    if (!res.changes) return false;
    return save(res.changes, editError);
  }

  function unpublish(port: number, proto: PortProto = "tcp"): Promise<boolean> {
    return save(listsAfterRemove(lists(), port, proto));
  }

  // "Open" and "Close" write the list of the row's own network; a refusal stays at the row.
  function saveOpened(slot: string, node: string, port: number, proto: PortProto, list: PortsConfigLists["opened"]): Promise<boolean> {
    const key = netRowKey({ node, port, proto });
    return exclusive(async () => {
      const changes = { "ports.opened": list };
      const res = await saveSlotFields(store, slot, changes, deps);
      const { [key]: _gone, ...rest } = openErrors.value;
      openErrors.value = res.ok ? rest : { ...rest, [key]: fieldErrorText(res.error, changes) };
      if (res.ok) saveStatus.value = { text: CORE_SAVED, cls: "saved" };
      if (res.ok) refreshState();
      return res.ok;
    });
  }

  const openedOf = (slot: string) => configPorts(netConfig(store, slot), "opened");

  function openNetPort(slot: string, node: string, port: number, local?: unknown, proto: PortProto = "tcp"): Promise<boolean> {
    const taken = new Set(takenLocals(store, { slot, node, port }, proto).keys());
    return saveOpened(slot, node, port, proto, openedAfterOpen(openedOf(slot), node, port, local, taken, proto));
  }

  function closeNetPort(slot: string, node: string, port: number, proto: PortProto = "tcp"): Promise<boolean> {
    return saveOpened(slot, node, port, proto, openedAfterClose(openedOf(slot), node, port, proto));
  }

  return { saveStatus, addError, editError, saving, openErrors, publish, edit, unpublish, openNetPort, closeNetPort };
}
