// The compact head of the Towns tab: a narrow screen and a single town. The tab title and the row of town tabs
// (with "+") are hidden: the town name already tops the page, and Settings keeps the link to add a town.
import { computed, type ComputedRef } from "vue";
import { useNarrow } from "../common/use-narrow.ts";
import { peersSlots } from "../core/slots.ts";
import type { Store } from "../core/store.ts";
import { joiningTabs } from "./net-tabs-view.ts";

/** True on a narrow screen when the node has one town, no join in progress, and the "add a town" tab is not open. */
export function useCompactHead(store: Store): ComputedRef<boolean> {
  const narrow = useNarrow();
  return computed(() => narrow.value && peersSlots(store.nets, store.slots).length === 1 && joiningTabs(store).length === 0 && store.peersTab !== "add");
}
