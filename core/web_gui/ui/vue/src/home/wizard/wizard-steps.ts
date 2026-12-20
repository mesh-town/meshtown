// The step graph of the setup wizard: the path is computed from the answers, Back/Next are neighbours in it.
// Pure functions, no framework imports.

import type { BrowserId, OsId } from "../browser/browser-setup.ts";
import type { SetupMark } from "../home-actions.ts";
import type { ProxyScope } from "../browser/proxy-scope.ts";

export type StepId = "join" | "scope" | "os" | "mode" | "browser" | "strict" | "guide" | "exit" | "connect" | "name" | "on";
export const STEP_IDS: StepId[] = ["join", "scope", "os", "mode", "browser", "strict", "guide", "exit", "connect", "name", "on"];
export type ModeId = "proxy" | "tunnel";
export type WizBrowser = BrowserId | "other";
export type NavKind = "next" | "skip" | "finish" | "done";

export interface WizardCtx {
  hasNet: boolean;
  inApp: boolean;
  /** The page is open in the iOS app: its node already runs, so the last step names the phone instead of `Connect`. */
  inIosApp?: boolean;
  proxyOn: boolean;
  scope: ProxyScope | null;
  os: OsId;
  skipped: boolean;
  router: boolean;
  /** The node reports a VPN and the page is open on Windows: only then the question has the VPN tile. */
  tunnel?: boolean;
  mode?: ModeId | null;
  /** The virtual network is running (`tunnel.status === "on"`): the last step of the VPN branch is answered. */
  vpnOn?: boolean;
}

export function isPhoneOs(os: OsId): boolean {
  return os === "android" || os === "ios";
}

/** The VPN was chosen in the one question: only a node that reports a VPN, on a system that has it. */
export function tunnelBranch(ctx: WizardCtx): boolean {
  return !!ctx.tunnel && ctx.scope === "system" && ctx.mode === "tunnel";
}

export type WhatId = "browser" | "proxy" | "tunnel";

/** The tile of the one question that is pressed now. */
export function whatOf(ctx: WizardCtx): WhatId {
  if (ctx.scope === "browser") return "browser";
  return tunnelBranch(ctx) ? "tunnel" : "proxy";
}

function scopePath(ctx: WizardCtx): StepId[] {
  if (tunnelBranch(ctx)) return ["scope", "mode", "on"];
  const phone = isPhoneOs(ctx.os);
  const strict: StepId[] = phone ? [] : ["strict"];
  if (ctx.scope === "browser") return ["scope", ...(phone ? [] : ["browser" as StepId]), ...strict, "guide"];
  return ["scope", "os", ...strict, "guide"];
}

export function wizardPath(ctx: WizardCtx): StepId[] {
  if (ctx.inIosApp) return ["join", "exit", "name"];
  if (ctx.inApp) return ["join", "exit", "connect"];
  if (!ctx.proxyOn || ctx.skipped) return ["join", "exit", "scope"];
  if (ctx.router) return ["join", "exit", "os", "guide"];
  return ["join", "exit", ...scopePath(ctx)];
}

/** Whether a step already has an answer: the system and the browser always do (detected), the scope once chosen. */
function answered(ctx: WizardCtx, id: StepId): boolean {
  if (id === "scope") return ctx.proxyOn && ctx.scope !== null;
  if (id === "mode") return ctx.mode != null;
  if (id === "on") return ctx.vpnOn === true;
  return id === "os" || id === "browser" || id === "strict";
}

/** The first step from `from` on that still wants an answer: the rows already answered do not stop the cursor. */
export function settleStep(ctx: WizardCtx, from: StepId): StepId {
  const path = wizardPath(ctx);
  const rest = path.slice(Math.max(path.indexOf(from), 0));
  return rest.find((id) => !answered(ctx, id)) ?? rest[rest.length - 1] ?? from;
}

export function startStep(ctx: WizardCtx, mark: string | null): StepId {
  if (!ctx.hasNet) return "join";
  const path = wizardPath(ctx);
  if (ctx.inApp || mark !== "browser") return path[1];
  return settleStep(ctx, path[2]);
}

export function validStep(ctx: WizardCtx, cur: StepId, mark: string | null): StepId {
  const joinedAlready = cur === "join" && ctx.hasNet;
  const guideWithoutScope = cur === "guide" && ctx.scope === null && !ctx.router;
  if (joinedAlready || guideWithoutScope || !wizardPath(ctx).includes(cur)) return startStep(ctx, mark);
  return cur;
}

export function nextStep(ctx: WizardCtx, cur: StepId): StepId | null {
  const path = wizardPath(ctx);
  const i = path.indexOf(cur);
  return i < 0 ? null : path[i + 1] ?? null;
}

export function prevStep(ctx: WizardCtx, cur: StepId): StepId | null {
  const path = wizardPath(ctx);
  const i = path.indexOf(cur);
  const prev = i > 0 ? path[i - 1] : null;
  return prev === "join" && ctx.hasNet ? null : prev;
}

export function stepProgress(ctx: WizardCtx, cur: StepId): { n: number; m: number } {
  const screens = screenList(ctx);
  return { n: Math.max(screens.indexOf(screenOf(cur)), 0) + 1, m: screens.length };
}

export function navKind(ctx: WizardCtx, cur: StepId): NavKind | null {
  if (cur === "join") return null;
  if (cur === "connect" || cur === "name") return "done";
  const path = wizardPath(ctx);
  if (cur === path[path.length - 1]) return "finish";
  if (cur === "exit") return "next";
  if (cur === "scope") return !ctx.proxyOn ? "next" : ctx.scope === null ? "skip" : null;
  return cur === "guide" ? "next" : null;
}

/** The mark written on entering a step: where a repeated visit returns (the exit step, or the steps after it). */
export function markOnEnter(step: StepId): SetupMark | null {
  if (step === "exit") return "exit";
  return step === "join" || step === "connect" || step === "name" ? null : "browser";
}

export type ScreenId = "choices" | "join" | "exit" | "connect" | "name";

/** The screen a step lives on: the questions and the instruction share one page, the other steps have their own. */
export function screenOf(step: StepId): ScreenId {
  return step === "scope" || step === "os" || step === "mode" || step === "on" || step === "browser" || step === "strict" || step === "guide" ? "choices" : step;
}

/** The screens of the path, in order: the counter and the strip count screens, not questions. */
function screenList(ctx: WizardCtx): ScreenId[] {
  return [...new Set(wizardPath(ctx).map(screenOf))];
}

/** The rows of the questions page: the choice steps of the path from the first up to the cursor. */
export function visibleRows(ctx: WizardCtx, cursor: StepId): StepId[] {
  const rows = wizardPath(ctx).filter((id) => screenOf(id) === "choices");
  return screenOf(cursor) === "choices" ? rows.slice(0, rows.indexOf(cursor) + 1) : rows;
}

/** Where the cursor lands when the answers changed the path and its step is gone: the next step it still has. */
export function reanchor(before: StepId[], after: StepId[], cur: StepId): StepId {
  const rest = before.slice(Math.max(before.indexOf(cur), 0));
  return rest.find((id) => after.includes(id)) ?? after[after.length - 1];
}

export function joinedLineOn(ctx: WizardCtx, cur: StepId): boolean {
  return ctx.hasNet && screenOf(wizardPath(ctx)[1]) === screenOf(cur);
}

export type StripState = "done" | "current" | "open" | "locked";
export interface StripStep { id: StepId; state: StripState }

function stripState(ctx: WizardCtx, id: StepId, i: number, at: number, visited: ReadonlySet<StepId>): StripState {
  if (id === "on" && answered(ctx, id)) return "done";
  if (i === at) return "current";
  if (id === "join" && ctx.hasNet) return "done";
  if (i < at) return "done";
  return visited.has(id) ? "open" : "locked";
}

/** The clickable strip over the path: what each step is now (passed, current, seen before, not reached yet). */
export function stripSteps(ctx: WizardCtx, cur: StepId, visited: ReadonlySet<StepId>): StripStep[] {
  const path = wizardPath(ctx);
  const at = path.indexOf(cur);
  return path.map((id, i) => ({ id, state: stripState(ctx, id, i, at, visited) }));
}

/** The strip over the screens: the questions page is one item, standing for the furthest of its rows that was seen. */
export function stripScreens(ctx: WizardCtx, cur: StepId, visited: ReadonlySet<StepId>): StripStep[] {
  const steps = stripSteps(ctx, cur, visited);
  const out: StripStep[] = [];
  for (const t of steps) {
    const last = out[out.length - 1];
    if (!last || screenOf(last.id) !== screenOf(t.id)) { out.push(t); continue; }
    const keep = last.state === "current" || t.state === "locked";
    if (!keep || t.state === "current") out[out.length - 1] = t;
  }
  return out;
}
