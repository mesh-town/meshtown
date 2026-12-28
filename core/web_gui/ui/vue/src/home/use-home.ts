/* The Home core wrapper for the section: form, computed views, observers and actions.
 * The logic is in `home-*.ts`, `exit/exit-list.ts`, `browser/browser-setup.ts`; here only `reactive`/`computed`/`watch`.
 * The notice after creating a network (`notice`) lives here, not in the join card: when a network appears the card
 * moves to "Settings", while the text stays in "Invite a member". */

import { computed, inject, onUnmounted, provide, reactive, ref, watch } from "vue";
import type { ComputedRef, InjectionKey, Ref } from "vue";
import type { ConfigDocument, ConfigMeta, NetBrief, NetworkInfo } from "../core/api-types.ts";
import { isMulti, netConfig, netName, netIdOf, stateOf, visibleSlots } from "../core/slots.ts";
import type { Store } from "../core/store.ts";
import { chosenCountry, chosenExitIds, getRememberedFor, markExitAutoPicked, wasExitAutoPicked } from "../common/exits.ts";
import { exitChoiceValue, proxySlotOf } from "../core/exit-via.ts";
import { netRing } from "./ring/net-ring.ts";
import type { NetRing } from "./ring/net-ring.ts";
import { exitGroups, rememberedIn } from "./exit/exit-groups.ts";
import type { ExitGroup } from "./exit/exit-groups.ts";
import { routeLine } from "./route-line.ts";
import { getPath } from "../settings/settings-fields.ts";
import { isAppUserAgent, proxyState } from "./browser/browser-setup.ts";
import { loadAnswers, saveBrowser, saveMode, saveOs, writeProxyScope } from "./browser/proxy-scope.ts";
import type { ProxyScope } from "./browser/proxy-scope.ts";
import { manualBrowser } from "./wizard/guide-content.ts";
import { freshCursor } from "./wizard/wizard-machine.ts";
import type { WizBrowser } from "./wizard/wizard-steps.ts";
import type { BrowserId, OsId, ProxyState, StepValue } from "./browser/browser-setup.ts";
import { exitWarning, memberExits, warnPanel } from "../members/exit-members.ts";
import type { ExitWarning } from "../members/exit-members.ts";
import { isMeExcluded } from "../members/members-ids.ts";
import { autoExitPick, exitCandidates, exitValue, findExitView, noPeersYet, offeredRemembered, otherExitSelector, pickOtherExit } from "./exit/exit-list.ts";
import type { ExitCandidate, FindExitView } from "./exit/exit-list.ts";
import {
  chooseDirect, chooseExit, clearHomeTimers, copyValue, createHomeForm, defaultHomeDeps, findExit, storageOf,
  readSetupMark, saveExitServer, saveName, writeSetupMark,
} from "./home-actions.ts";
import type { ExitSaveResult, HomeDeps, HomeForm, SetupMark } from "./home-actions.ts";
import { activeTabOf, cardOrder, configFieldAccess, HOME_ORDER, homeMode, netRowView, nodeNameFieldValue, statePanel, statusChips } from "./home-view.ts";
import type { CardKey, HomeMode, HomeTab, NetRowView, PanelCtx, StatusChip, StatePanelView } from "./home-view.ts";
import { useVpnAsk } from "./use-vpn-ask.ts";
import { singlePanelCtx } from "./vpn-route.ts";
import { ringView, type RingView } from "./ring/ring-view.ts";
import { joinProgress } from "./join/join-progress.ts";
import type { JoinProgress, JoinSent } from "./join/join-progress.ts";
import { exitServerHint, membersCountText, netStatusText } from "./home-words.ts";

interface ExitServerView {
  checked: boolean;
  readOnly: boolean;
  cliNote: string;
  hint: string;
}

export type { ExitGroup };

interface NameView {
  readOnly: boolean;
  cliNote: string;
  value: string;
}

/** What `useHome` gives to the Home cards. */
export type NetTileView = NetRowView & { ring: NetRing };

export interface HomeContext {
  form: HomeForm;
  setupMark: Ref<string | null>;
  notice: Ref<string>;
  candidates: ComputedRef<ExitCandidate[]>;
  warning: ComputedRef<ExitWarning | null>;
  networkLabel: ComputedRef<string | null>;
  exitServer: ComputedRef<ExitServerView>;
  hasNet: ComputedRef<boolean>;
  searching: ComputedRef<boolean>;
  mode: ComputedRef<HomeMode>;
  homeTab: Ref<HomeTab | null>;
  activeTab: ComputedRef<HomeTab>;
  joinSent: Ref<JoinSent | null>;
  progress: ComputedRef<JoinProgress | null>;
  panel: ComputedRef<StatePanelView>;
  ring: ComputedRef<RingView | null>;
  order: ComputedRef<CardKey[]>;
  multi: ComputedRef<boolean>;
  netRows: ComputedRef<NetTileView[]>;
  chips: ComputedRef<StatusChip[]>;
  exitGroups: ComputedRef<ExitGroup[]>;
  findView: ComputedRef<FindExitView>;
  proxy: ComputedRef<ProxyState>;
  members: ComputedRef<string | null>;
  netStatus: ComputedRef<string | null>;
  nameView: ComputedRef<NameView>;
  /** `value` as in `exitValue`: the bare id with one network, "<slot>|<id>" with several. */
  chooseExit: (value: string) => Promise<ExitSaveResult>;
  /** The `value` of the exit in the leading network (for the site-check buttons). */
  viaValue: (idFull: string) => string;
  /** Several networks and the proxy points to none of them. */
  noProxyNet: ComputedRef<boolean>;
  chooseDirect: () => Promise<ExitSaveResult>;
  findExit: () => Promise<"empty" | "sent" | "failed">;
  saveName: () => Promise<"same" | "saved" | "failed">;
  saveExitServer: (checked: boolean) => Promise<ExitSaveResult>;
  copy: (kind: StepValue, value?: string) => Promise<"fallback" | "copied">;
  pickBrowser: (id: BrowserId) => void;
  pickOs: (id: OsId) => void;
  pickScope: (scope: ProxyScope) => void;
  /** The browser clicked in the wizard: the answer and the manual block's browser at once. */
  pickWizBrowser: (browser: WizBrowser) => void;
  toggleBrowser: () => void;
  pickOther: () => void;
  /** The panel buttons: turn the virtual network on; open the Setup tab (to join a town). */
  turnVpnOn: () => Promise<void>;
  cancelVpn: () => Promise<void>;
  openSetup: () => void;
  setMark: (mark: SetupMark, keepCursor?: boolean) => void;
}

// With nobody else in the network the status line stays hidden: the counter already says it.
const hasOthers = (state: Store["state"]): boolean => ((state && state.peers) || []).some((p) => !p.self);

export const HOME_KEY: InjectionKey<HomeContext> = Symbol("meshtown.home");

const netOf = (store: Store): NetworkInfo | null => (store.state && store.state.network) || null;

// The server-side config meta of a slot: the main one lives in the store, others in their slice.
const metaOf = (store: Store, slot: string): ConfigMeta | null => (slot === "main" ? store.configMeta : (store.slots[slot]?.configMeta ?? null));

const shownBriefs = (store: Store): NetBrief[] => {
  const ids = visibleSlots(store.nets, store.slots);
  return ids.map((id) => store.nets.find((n) => n.id === id)).filter((n): n is NetBrief => n !== undefined);
};

// Slots whose exits are listed: those that carry the proxy.
function proxySlots(store: Store): string[] {
  return shownBriefs(store).filter((n) => n.proxy).map((n) => n.id);
}

// The network that holds an exit: the shown slot where it is a member, else one whose route lists it, else the first proxy slot.
function panelCtx(store: Store): PanelCtx {
  const holder = (peerId: string): string | null => {
    const slots = visibleSlots(store.nets, store.slots);
    const member = slots.find((id) => (stateOf(store, id)?.peers || []).some((p) => !p.self && p.id_full === peerId));
    const routed = slots.find((id) => (stateOf(store, id)?.route?.exits || []).some((e) => e.id_full === peerId));
    return member ?? routed ?? proxySlots(store)[0] ?? null;
  };
  return {
    multi: isMulti(store),
    head: routeLine(store),
    netOf: (peerId) => { const slot = holder(peerId); return slot === null ? null : netName(store.nets, slot); },
    linkDown: (peerId) => {
      const brief = store.nets.find((n) => n.id === holder(peerId));
      return !!brief && brief.route_state === "unavailable" && brief.peers_online === 0;
    },
  };
}

// While the name is not being edited and has no focus — the field follows the saved value.
function syncName(form: HomeForm, value: string): void {
  const name = form.name;
  if (name.focused || name.draft !== name.original) return;
  name.draft = value;
  name.original = value;
}

// During our PUT the choice is not overwritten — the PUT itself will return or confirm it.
function syncExit(form: HomeForm, value: string): void {
  if (form.exitSavesInFlight) return;
  form.exitChoice = value;
}

// An explicit tab choice lives until reload; "Done" in the setup resets it — "Main" opens.
// "Set up again" and "Done" start the wizard over: its cursor is derived from the answers again.
function useMark(store: Store, deps: HomeDeps, homeTab: Ref<HomeTab | null>, form: HomeForm): { setupMark: Ref<string | null>; setMark: (mark: SetupMark, keepCursor?: boolean) => void } {
  const setupMark = ref<string | null>(readSetupMark(deps.storage));
  const reread = () => { setupMark.value = readSetupMark(deps.storage) || setupMark.value; };
  const setMark = (mark: SetupMark, keepCursor = false): void => {
    writeSetupMark(mark, deps.storage);
    setupMark.value = mark;
    if (mark === "done") homeTab.value = null;
    if (!keepCursor) form.wizard = freshCursor();
  };
  watch(() => store.state, reread);
  return { setupMark, setMark };
}

function useNotice(store: Store): Ref<string> {
  const notice = ref("");
  watch(() => netIdOf(store), (id, prev) => { if (prev && id !== prev) notice.value = ""; });
  return notice;
}

// The form with the wizard's answers remembered from earlier visits; what was only detected is not remembered.
function seededForm(deps: HomeDeps): HomeForm {
  const form = createHomeForm();
  const { scope, os, pick, mode } = loadAnswers(deps.storage);
  Object.assign(form.browser, { scope, os, pick, mode, choice: pick && manualBrowser(pick) });
  return form;
}

// Proxy off — an empty string (there are no buttons then).
const proxyCopyText = (proxy: ProxyState, kind: StepValue): string => (proxy.on ? (kind === "lan" ? proxy.lan?.[0]?.addr : kind === "pac" ? proxy.pacUrl : proxy[kind]) ?? "" : "");

const proxyOf = (store: Store, form: HomeForm, deps: HomeDeps): ProxyState => proxyState(store.state, form.browser.choice, deps.userAgent, form.browser.os);

// Inside the phone app, a node that joined a network picks the nearest online exit once, when none was ever chosen.
function useAutoExit(store: Store, deps: HomeDeps, auto: ComputedRef<ExitGroup | undefined>, pick: (slot: string, id: string) => unknown): void {
  const idle = (): boolean => isAppUserAgent(deps.userAgent) && !!store.config && !!netOf(store) && !wasExitAutoPicked(storageOf(deps));
  const slot = (): string => auto.value?.slot ?? store.lead;
  const noCountry = (): boolean => chosenCountry(store, store.lead) === null && chosenCountry(store, slot()) === null;
  const free = (): boolean => noCountry() && chosenExitIds(store).length === 0 && offeredRemembered(stateOf(store, slot()), getRememberedFor(slot(), storageOf(deps))).length === 0;
  watch(auto, (group) => {
    const id = idle() && free() ? autoExitPick(group?.items ?? []) : null;
    if (id === null) return;
    markExitAutoPicked(storageOf(deps));
    pick(group!.slot, id);
  }, { immediate: true });
}

// The first other online exit over the groups, as a selector of its radio.
function otherSelector(groups: ExitGroup[], multi: boolean): string {
  const group = groups.find((g) => pickOtherExit(g.items) !== "");
  if (!group) return otherExitSelector("");
  return otherExitSelector(pickOtherExit(group.items), multi ? group.slot : undefined);
}

// The remembered ids shown on one network.
function leadRemembered(store: Store, deps: HomeDeps): string[] {
  return getRememberedFor(store.lead, storageOf(deps));
}

export function useHome(store: Store, deps: HomeDeps = defaultHomeDeps): HomeContext {
  const form = reactive(seededForm(deps));
  const homeTab = ref<HomeTab | null>(null);
  const { setupMark, setMark } = useMark(store, deps, homeTab, form);
  const mode = computed(() => homeMode(store.state, setupMark.value));
  const notice = useNotice(store);
  const chosen = computed(() => chosenExitIds(store));
  const warning = computed(() => exitWarning(chosen.value, store.members, isMeExcluded(store.state, store.members), store.state));
  const multi = computed(() => isMulti(store));
  const leadCandidates = computed(() => memberExits(exitCandidates(store.state, chosen.value, leadRemembered(store, deps)), store.members));
  const groups = computed(() => (multi.value ? exitGroups(store, chosen.value, rememberedIn(storageOf(deps))) : [{ slot: store.lead, title: "", items: leadCandidates.value, country: chosenCountry(store, store.lead) }]));
  const autoGroup = computed(() => groups.value.find((g) => g.slot === (proxySlotOf(store) ?? store.lead)));
  const candidates = computed(() => (multi.value ? groups.value.flatMap((g) => g.items) : leadCandidates.value));
  const joinSent = ref<JoinSent | null>(null);
  const progress = computed(() => joinProgress(store.state, joinSent.value, store.absence ?? null));
  const vpn = useVpnAsk(store, form);
  const panel = computed(() => warnPanel(statePanel(store.state, store.absence ?? null, progress.value, multi.value ? panelCtx(store) : singlePanelCtx(store, vpn.ask.value)), warning.value));
  const networkLabel = computed(() => netOf(store)?.label || null);
  const exitServer = computed((): ExitServerView => {
    const checked = !!getPath(netConfig(store, store.lead) as ConfigDocument | null, "exit.enabled");
    return { checked, ...configFieldAccess(metaOf(store, store.lead), "exit.enabled"), hint: exitServerHint(checked) };
  });

  useAutoExit(store, deps, autoGroup, (slot, id) => chooseExit(form, store, exitValue(slot, id, multi.value), deps));
  // On every overview: a refused switch leaves the summary as it was, so the radio goes back to the truth.
  watch([() => store.nets, () => exitChoiceValue(store)], () => syncExit(form, exitChoiceValue(store)), { immediate: true });
  watch(() => nodeNameFieldValue(netConfig(store, store.lead), store.state), (v) => syncName(form, v), { immediate: true });
  // Whichever tile or wizard answer sets the mode, the page remembers it, so a reload keeps the tile chosen.
  watch(() => form.browser.mode, (m) => { if (m) saveMode(m, deps.storage); });
  onUnmounted(() => clearHomeTimers(form, deps));

  return {
    form, setupMark, notice, candidates, warning, networkLabel, exitServer,
    hasNet: computed(() => !!netOf(store)),
    searching: computed(() => noPeersYet(store.state)),
    mode,
    homeTab,
    activeTab: computed(() => activeTabOf(homeTab.value, mode.value)),
    joinSent, progress, panel,
    ring: computed(() => (multi.value || panel.value.busy ? null : ringView(store.state))),
    order: computed(() => cardOrder(store.state, HOME_ORDER, multi.value)),
    multi,
    netRows: computed(() => shownBriefs(store).map((b) => ({ ...netRowView(b, store.slots[b.id], netName(store.nets, b.id)), ring: netRing(store, b.id) }))),
    chips: computed(() => statusChips(store.nets, visibleSlots(store.nets, store.slots))),
    exitGroups: groups,
    findView: computed(() => findExitView(store.state, form.findDomain)),
    proxy: computed(() => proxyOf(store, form, deps)),
    members: computed(() => membersCountText(store.state)),
    netStatus: computed(() => (hasOthers(store.state) ? netStatusText(store.state) : null)),
    nameView: computed(() => ({ ...configFieldAccess(metaOf(store, store.lead), "node.name"), value: nodeNameFieldValue(netConfig(store, store.lead), store.state) })),
    chooseExit: (value: string) => chooseExit(form, store, value, deps),
    viaValue: (idFull: string) => exitValue(store.lead, idFull, multi.value),
    noProxyNet: computed(() => multi.value && proxySlotOf(store) === null),
    chooseDirect: () => chooseDirect(form, store, deps),
    findExit: () => findExit(form, deps),
    saveName: () => saveName(form, store, deps),
    saveExitServer: (checked: boolean) => saveExitServer(form, store, checked, deps),
    copy: (kind: StepValue, value?: string) => copyValue(form, kind, value ?? proxyCopyText(proxyOf(store, form, deps), kind), deps),
    pickBrowser: (id: BrowserId) => { form.browser.choice = id; },
    pickOs: (id: OsId) => { form.browser.os = id; saveOs(id, deps.storage); },
    pickScope: (scope: ProxyScope) => { form.browser.scope = scope; writeProxyScope(scope, deps.storage); },
    pickWizBrowser: (browser: WizBrowser) => {
      form.browser.pick = browser;
      form.browser.choice = manualBrowser(browser);
      saveBrowser(browser, deps.storage);
    },
    toggleBrowser: () => { form.browser.open = !form.browser.open; },
    turnVpnOn: vpn.turnVpnOn,
    cancelVpn: vpn.cancelVpn,
    openSetup: () => { homeTab.value = "wizard"; },
    pickOther: () => deps.focus(otherSelector(groups.value, multi.value)),
    setMark,
  };
}

// Cards take the section's shared `useHome`; one mounted on its own creates its own and shares it with its children.
export function useHomeContext(store: Store): HomeContext {
  const shared = inject(HOME_KEY, null);
  if (shared) return shared;
  const own = useHome(store);
  provide(HOME_KEY, own);
  return own;
}
