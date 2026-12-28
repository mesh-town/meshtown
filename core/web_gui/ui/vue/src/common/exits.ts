// Pure helpers for the remembered and auto-picked exits kept in `localStorage`.
import type { NodeState, ConfigDocument } from "../core/api-types.ts";
import type { Store } from "../core/store.ts";
import { isSlotId, stateOf } from "../core/slots.ts";

/* Chosen exits: the pure parts of the choice and the key
 * `meshtown.exitsRemembered` — the page's shared contract. */

export const REMEMBERED_KEY = "meshtown.exitsRemembered";

export const AUTO_PICKED_KEY = "meshtown.exitAutoPicked";

type ExitsStorage = Pick<Storage, "getItem" | "setItem">;

interface RememberedExit {
  id: string;
  slot: string;
}

function parseEntry(item: unknown): RememberedExit | null {
  if (typeof item !== "object" || item === null) return null;
  const { id, slot } = item as { id?: unknown; slot?: unknown };
  return typeof id === "string" && typeof slot === "string" && isSlotId(slot) ? { id, slot } : null;
}

export function getRememberedEntries(storage: ExitsStorage = localStorage): RememberedExit[] {
  try {
    const raw = storage.getItem(REMEMBERED_KEY);
    const value: unknown = raw === null ? null : JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    return value.map(parseEntry).filter((e): e is RememberedExit => e !== null);
  } catch (err) {
    return [];
  }
}

export function setRememberedEntries(entries: RememberedExit[], storage: ExitsStorage = localStorage): void {
  try {
    const items = entries.map((e) => ({ id: e.id, slot: e.slot }));
    storage.setItem(REMEMBERED_KEY, JSON.stringify(items));
  } catch (err) {
    /* storage unavailable — the choice simply won't be remembered */
  }
}

export function getRememberedFor(slot: string, storage: ExitsStorage = localStorage): string[] {
  return getRememberedEntries(storage)
    .filter((e) => e.slot === slot)
    .map((e) => e.id);
}

// Only the entries of `slot` are replaced; other networks' entries stay.
export function setRememberedFor(slot: string, ids: string[], storage: ExitsStorage = localStorage): void {
  const others = getRememberedEntries(storage).filter((e) => e.slot !== slot);
  const own = ids.map((id) => ({ id, slot }));
  setRememberedEntries(slot === "main" ? [...own, ...others] : [...others, ...own], storage);
}

const REMEMBERED_MAX = 8;

// Appends the ids that the slot does not hold yet: the order of the existing entries stays, the oldest go over the limit.
export function addRememberedFor(slot: string, ids: string[], storage: ExitsStorage = localStorage): void {
  const have = getRememberedFor(slot, storage);
  const added = ids.filter((id, i) => !have.includes(id) && ids.indexOf(id) === i);
  setRememberedFor(slot, [...have, ...added].slice(-REMEMBERED_MAX), storage);
}

export function configExits(config: ConfigDocument | null | undefined): string[] {
  return (config && config.route && config.route.exits) || [];
}

// The page config is no older than the node's route snapshot — take the config; a snapshot older than the config —
// the snapshot (a tray edit or another tab).
export function pickChosenExits(state: NodeState | null, configList: string[], configRev: number | null): string[] {
  if (!state || !state.route) return configList;
  const route = state.route;
  const fromRoute = () => route.exits.filter((e) => !e.by_country).map((e) => e.id_full);
  if (configRev === null) return fromRoute();
  return state.config_rev <= configRev ? configList : fromRoute();
}

export function chosenExitIds(store: Store): string[] {
  return pickChosenExits(store.state, configExits(store.config), store.configRev);
}

export function configCountry(config: ConfigDocument | null | undefined): string | null {
  return config?.route?.country ?? null;
}

// The same freshness rule as `pickChosenExits`.
export function pickChosenCountry(state: NodeState | null, fromConfig: string | null, configRev: number | null): string | null {
  if (!state || !state.route) return fromConfig;
  const fromRoute = state.route.country ?? null;
  if (configRev === null) return fromRoute;
  return state.config_rev <= configRev ? fromConfig : fromRoute;
}

// `route.country` of one town; only the leading town has its config in `store.config`.
export function chosenCountry(store: Store, slot: string): string | null {
  if (slot !== store.lead) return stateOf(store, slot)?.route?.country ?? null;
  return pickChosenCountry(store.state, configCountry(store.config), store.configRev);
}

export function wasExitAutoPicked(storage: ExitsStorage | null): boolean {
  try {
    return storage!.getItem(AUTO_PICKED_KEY) !== null;
  } catch (err) {
    return true; // no storage — the pick could not be made once, so it is not made at all
  }
}

export function markExitAutoPicked(storage: ExitsStorage | null): void {
  try {
    storage!.setItem(AUTO_PICKED_KEY, "1");
  } catch (err) {
    /* storage unavailable */
  }
}
