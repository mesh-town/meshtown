/* The setup wizard on the page: the answers and the cursor live in the section's `form`; `applyEvent` computes every
 * move, this file feeds it the environment and carries out what a move needs (the answers, the mark, the focus). */

import { computed, nextTick, onUnmounted, watch } from "vue";
import type { ComputedRef } from "vue";
import type { Store } from "../../core/store.ts";
import { homeHash, homeStep } from "../../shell/nav.ts";
import { lanMode } from "../../lan/nets-view.ts";
import { detectOs, inAppPage, inIosApp, pageUserAgent, proxyView } from "../browser/browser-setup.ts";
import type { OsId } from "../browser/browser-setup.ts";
import { tunnelView } from "../tunnel-toggle.ts";
import { useHomeContext } from "../use-home.ts";
import type { Guide } from "./guide-content.ts";
import { tunnelOffered } from "./what-options.ts";
import { applyEvent, ctxOf, guideOf, shownBrowser, shownOs, stepOf } from "./wizard-machine.ts";
import { scrollTarget } from "./scroll-target.ts";
import type { WizardEnv, WizardEvent, WizardState } from "./wizard-machine.ts";
import { joinedLineOn, markOnEnter, navKind, prevStep, screenOf, stepProgress, stripScreens, visibleRows, whatOf } from "./wizard-steps.ts";
import type { NavKind, WhatId, ScreenId, StepId, StripStep, WizBrowser, WizardCtx } from "./wizard-steps.ts";

export interface WizardView {
  step: ComputedRef<StepId>;
  screen: ComputedRef<ScreenId>;
  rows: ComputedRef<StepId[]>;
  ctx: ComputedRef<WizardCtx>;
  router: ComputedRef<boolean>;
  progress: ComputedRef<{ n: number; m: number }>;
  strip: ComputedRef<StripStep[]>;
  back: ComputedRef<boolean>;
  nav: ComputedRef<NavKind | null>;
  os: ComputedRef<OsId>;
  browser: ComputedRef<WizBrowser>;
  guide: ComputedRef<Guide>;
  joined: ComputedRef<boolean>;
  pickWhat: (w: WhatId) => void;
  what: ComputedRef<WhatId>;
  pickOs: (o: OsId) => void;
  pickBrowser: (b: WizBrowser) => void;
  goNext: () => void;
  goBack: () => void;
  goStep: (id: StepId) => void;
  skip: () => void;
  toSystem: () => void;
  finish: () => void;
  /** The name step: the typed name is empty. */
  nameEmpty: ComputedRef<boolean>;
  /** The name step: saves the typed name; the wizard closes only when the result is not "failed". */
  saveName: () => Promise<"same" | "saved" | "failed">;
}

/** Moves the focus to an element once the DOM has the new screen, and brings it into view. */
function focusById(id: string): void {
  const el = document.getElementById(id);
  el?.focus({ preventScroll: true });
  const row = el?.closest(".wizard-row") ?? el;
  if (!row) return;
  const card = row.closest(".wizard-card");
  const top = card ? card.getBoundingClientRect().top : null;
  if (card && scrollTarget(top, row.getBoundingClientRect().bottom, document.documentElement.clientHeight) === "card") {
    card.scrollIntoView?.({ block: "start", behavior: "smooth" });
  } else {
    row.scrollIntoView?.({ block: "nearest", behavior: "smooth" });
  }
}


export function useWizard(store: Store): WizardView {
  const { form, hasNet, setupMark, ...h } = useHomeContext(store);
  const inApp = inAppPage();
  const env = computed<WizardEnv>(() => ({
    hasNet: hasNet.value, inApp, inIosApp: inIosApp(), proxyOn: proxyView(store.state).on, mark: setupMark.value, lan: lanMode(store.state ?? {}),
    tunnel: tunnelOffered(store), vpnOn: tunnelView(store.state)?.running === true, uaOs: detectOs(pageUserAgent()),
  }));
  const state = computed<WizardState>(() => ({ scope: form.browser.scope, os: form.browser.os, pick: form.browser.pick, mode: form.browser.mode, ...form.wizard }));
  const ctx = computed<WizardCtx>(() => ctxOf(state.value, env.value));
  const step = computed(() => stepOf(state.value, env.value));
  const strip = computed(() => stripScreens(ctx.value, step.value, new Set(form.wizard.visited)));

  watch(step, (s) => { if (!form.wizard.visited.includes(s)) form.wizard.visited = [...form.wizard.visited, s]; }, { immediate: true });

  // After a step change the focus goes to the heading of the new row (or of the new screen); not on mount.
  let pendingFocus: StepId | null = null;
  watch(step, (s) => {
    const id = pendingFocus ?? s;
    pendingFocus = null;
    focusById(screenOf(id) === "choices" ? `wizard-q-${id}` : "wizard-q");
  }, { flush: "post" });

  const focusSoon = (id: StepId): void => { void nextTick(() => focusById(`wizard-q-${id}`)); };

  // The focus a strip click asks for: a row of the questions page, reached from another screen once the page is open.
  const focusStrip = (id: StepId): void => {
    if (screenOf(id) !== "choices" || !strip.value.some((t) => t.id === id && t.state !== "locked" && t.state !== "current")) return;
    if (screenOf(step.value) === "choices") focusById(`wizard-q-${id}`);
    else pendingFocus = id;
  };

  const commitAnswers = (before: WizardState, after: WizardState): void => {
    if (after.scope !== before.scope && after.scope) h.pickScope(after.scope);
    if (after.os !== before.os && after.os) h.pickOs(after.os);
    if (after.mode !== before.mode) form.browser.mode = after.mode ?? null;
    if (after.pick !== before.pick && after.pick) h.pickWizBrowser(after.pick);
  };

  const dispatch = (ev: WizardEvent): void => {
    const before = state.value;
    const from = step.value;
    const after = applyEvent(before, env.value, ev);
    if (ev.kind === "strip") focusStrip(ev.id);
    commitAnswers(before, after);
    form.wizard = { at: after.at, skipped: after.skipped, visited: after.visited };
    const mark = from === step.value ? null : markOnEnter(step.value);
    if (mark) h.setMark(mark, true);
    if (ev.kind === "toSystem") focusSoon("os");
  };

  // The address names the step: `#home/<step>`, written without a history entry and without `hashchange`.
  // An address step opens when the strip lets the user go there (passed or seen before); any other one is corrected.
  const writeAddress = (): void => {
    if (store.activeSection !== "home" || location.hash === homeHash(step.value)) return;
    history.replaceState(history.state, "", homeHash(step.value));
  };
  const openAddress = (): void => {
    const want = homeStep(location.hash);
    if (want !== null && want !== step.value) dispatch({ kind: "strip", id: want });
    writeAddress();
  };
  const onHash = (): void => { if (homeStep(location.hash) !== null) openAddress(); };
  openAddress();
  watch(step, writeAddress);
  addEventListener("hashchange", onHash);
  onUnmounted(() => {
    removeEventListener("hashchange", onHash);
    if (homeStep(location.hash) !== null) history.replaceState(history.state, "", homeHash());
  });

  return {
    step, strip, ctx, router: computed(() => env.value.lan === "router"), goStep: (id) => dispatch({ kind: "strip", id }),
    rows: computed(() => visibleRows(ctx.value, step.value)), screen: computed(() => screenOf(step.value)),
    os: computed(() => shownOs(state.value, env.value)),
    browser: computed(() => shownBrowser(state.value, env.value)),
    guide: computed(() => guideOf(state.value, env.value)),
    progress: computed(() => stepProgress(ctx.value, step.value)),
    back: computed(() => screenOf(step.value) !== "choices" && prevStep(ctx.value, step.value) !== null),
    nav: computed(() => navKind(ctx.value, step.value)),
    joined: computed(() => joinedLineOn(ctx.value, step.value)),
    pickWhat: (value) => dispatch({ kind: "what", value }),
    what: computed(() => whatOf(ctx.value)),
    pickOs: (value) => dispatch({ kind: "os", value }),
    pickBrowser: (value) => dispatch({ kind: "browser", value }),
    goNext: () => dispatch({ kind: "next" }),
    goBack: () => dispatch({ kind: "back" }),
    skip: () => { dispatch({ kind: "skip" }); h.setMark("done"); },
    toSystem: () => dispatch({ kind: "toSystem" }),
    finish: () => h.setMark("done"),
    nameEmpty: computed(() => step.value === "name" && form.name.draft.trim() === ""),
    saveName: () => h.saveName(),
  };
}
