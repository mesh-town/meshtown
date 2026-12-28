/* Exit choice across networks: the "Exit via …" buttons of "Networks", "Site checks" and "Home".
 * The browser proxy follows one network (`brief.proxy`); an exit picked in another network moves it there. */

import type { SaveDeps } from "./save-config.ts";
import type { Store } from "./store.ts";
import { refetchConfig, saveConfigFields, saveSlotFields, fieldErrorText } from "./save-config.ts";
import type { ConfigChanges } from "./save-config.ts";
import { isMulti, stateOf, visibleSlots } from "./slots.ts";
import { addRememberedFor, chosenCountry, chosenExitIds } from "../common/exits.ts";
import { countryChoice, countryOfChoice, exitValue } from "../home/exit/exit-list.ts";
import { api as coreApi } from "./api.ts";
import { CORE_SAVED } from "./core-texts.ts";

// `deps` — as for `saveConfigFields` plus `remember(exits)` (by default the page's localStorage).
export interface ExitSaveStatus {
  text: string;
  cls: string;
}

type ExitDeps = SaveDeps & { remember?: (exits: string[]) => void };

const briefOf = (store: Store, slot: string) => store.nets.find((n) => n.id === slot);

// The shown slot the browser proxy goes through; `null` when it points to no shown network.
export function proxySlotOf(store: Store): string | null {
  const ids = visibleSlots(store.nets, store.slots);
  return ids.find((id) => briefOf(store, id)?.proxy === true) ?? null;
}

// The exits the person chose, by the summary: without the member that `route.country` picked.
function briefExits(store: Store, slot: string): string[] {
  const exits = stateOf(store, slot)?.route?.exits || [];
  const picked = new Set(exits.filter((e) => e.by_country).map((e) => e.id_full));
  return (briefOf(store, slot)?.exits || []).filter((id) => !picked.has(id));
}

// The exit the proxy uses now. One network: the page config (it is the freshest), else the summary;
// several: the proxy slot's summary.
function currentExit(store: Store): { slot: string; id: string } | null {
  const slot = isMulti(store) ? proxySlotOf(store) : store.lead;
  if (slot === null) return null;
  const id = (isMulti(store) ? undefined : chosenExitIds(store)[0]) ?? briefExits(store, slot)[0];
  return id === undefined ? null : { slot, id };
}

// A chosen country goes before a chosen exit.
export const exitChoiceValue = (store: Store): string => {
  const slot = isMulti(store) ? proxySlotOf(store) : store.lead;
  const country = slot === null ? null : chosenCountry(store, slot);
  if (slot !== null && country !== null) return exitValue(slot, countryChoice(country), isMulti(store));
  const cur = currentExit(store);
  return cur === null ? "" : exitValue(cur.slot, cur.id, isMulti(store));
};

// Remembers the exit in play so that the row stays in the list after "Directly".
export function rememberCurrentExit(store: Store, remember: (slot: string, ids: string[]) => void): void {
  const cur = currentExit(store);
  if (cur !== null) remember(cur.slot, [cur.id]);
}

const statusOf = (ok: boolean, error: Parameters<typeof fieldErrorText>[0] | null, changes: ConfigChanges): ExitSaveStatus =>
  ok || error === null ? { text: CORE_SAVED, cls: "saved" } : { text: fieldErrorText(error, changes), cls: "field-error-text" };

async function putProxyNet(store: Store, slot: string, deps: ExitDeps): Promise<ExitSaveStatus> {
  const changes = { "proxy.net": slot };
  const res = await saveConfigFields(store, changes, deps);
  return statusOf(res.ok, res.ok ? null : res.error, changes);
}

// `route.exits` and `route.country` of one town.
interface RouteChoice {
  exits: string[];
  country: string | null;
}

function choiceOf(id: string): RouteChoice {
  const country = countryOfChoice(id);
  return country === null ? { exits: [id], country: null } : { exits: [], country };
}

const fieldsOf = (choice: RouteChoice): ConfigChanges => ({ "route.exits": choice.exits, "route.country": choice.country });

const sameExits = (a: string[], b: string[]): boolean => a.length === b.length && a.every((id, i) => id === b[i]);

// The node moves the proxy on its own only for a changed, non-empty `route.exits` or `route.country`.
function nodeMovesProxy(now: RouteChoice, next: RouteChoice): boolean {
  const exits = next.exits.length > 0 && !sameExits(now.exits, next.exits);
  return exits || (next.country !== null && next.country !== now.country);
}

// What to write: the `route` fields of the town, and `proxy.net` when the node would not move the proxy.
function writePlan(store: Store, slot: string, next: RouteChoice): { route: boolean; proxy: boolean } {
  const brief = briefOf(store, slot);
  if (!isMulti(store) || !brief || brief.proxy) return { route: true, proxy: false };
  const now = { exits: briefExits(store, slot), country: chosenCountry(store, slot) };
  if (nodeMovesProxy(now, next)) return { route: true, proxy: false };
  return { route: !(sameExits(now.exits, next.exits) && now.country === next.country), proxy: true };
}

// The primary town takes one PUT; another town has its own config, so `proxy.net` is a second one.
async function writeChoice(store: Store, slot: string, next: RouteChoice, plan: { route: boolean; proxy: boolean }, deps: ExitDeps): Promise<ExitSaveStatus> {
  if (!plan.route) return putProxyNet(store, slot, deps);
  if (plan.proxy && slot === "main") return writeExit(store, slot, { ...fieldsOf(next), "proxy.net": slot }, deps);
  const res = await writeExit(store, slot, fieldsOf(next), deps);
  return plan.proxy && res.cls === "saved" ? putProxyNet(store, slot, deps) : res;
}

// `idFull` is a member id or `countryChoice(code)`.
export async function saveExitIn(store: Store, slot: string, idFull: string, deps: ExitDeps = {}): Promise<ExitSaveStatus> {
  const remember = deps.remember || ((ids: string[]) => addRememberedFor(slot, ids));
  const next = choiceOf(idFull);
  const plan = writePlan(store, slot, next);
  const hadMain = chosenExitIds(store).length > 0 || chosenCountry(store, "main") !== null;
  const res = await writeChoice(store, slot, next, plan, deps);
  if (res.cls !== "saved") return res;
  if (next.exits.length) remember(next.exits);
  if (slot !== "main" || (plan.proxy && hadMain)) await rereadMain(store, deps);
  return res;
}

// The node rewrites the primary config while it moves the proxy; its reply to the write does not carry the new revision.
async function rereadMain(store: Store, deps: ExitDeps): Promise<void> {
  try {
    await refetchConfig(store, { api: deps.api ?? coreApi });
  } catch (err) {
    /* the next save refetches on a stale revision anyway */
  }
}

async function writeExit(store: Store, slot: string, changes: ConfigChanges, deps: ExitDeps): Promise<ExitSaveStatus> {
  const res = slot === "main" ? await saveConfigFields(store, changes, deps) : await saveSlotFields(store, slot, changes, deps);
  return statusOf(res.ok, res.ok ? null : res.error, changes);
}

// "Directly": no exit; if the proxy sits in another network it comes back to the primary one in the same PUT.
export async function saveDirect(store: Store, deps: SaveDeps = {}): Promise<ExitSaveStatus> {
  const away = isMulti(store) && proxySlotOf(store) !== "main";
  const none = fieldsOf({ exits: [], country: null });
  const changes: ConfigChanges = away ? { ...none, "proxy.net": "main" } : none;
  const res = await saveConfigFields(store, changes, deps);
  return statusOf(res.ok, res.ok ? null : res.error, changes);
}
