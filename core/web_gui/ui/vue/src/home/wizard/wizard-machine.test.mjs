/* The wizard state machine (`wizard-machine.ts`): every chain of up to three events from four starts keeps the
 * invariants of the shown page; the cases that used to lose or contradict an answer are pinned one by one. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { browserTiles, defaultBrowser, guideFor } from "./guide-content.ts";
import { applyEvent, ctxOf, freshCursor, guideOf, shownBrowser, shownOs, shownScope, stepOf } from "./wizard-machine.ts";
import { screenOf, stripSteps, visibleRows, wizardPath } from "./wizard-steps.ts";

const STEPS = ["join", "scope", "os", "browser", "guide", "exit", "connect"];
const env = (over = {}) => ({ hasNet: true, inApp: false, proxyOn: true, mark: null, lan: "none", uaOs: "mac", ...over });
const state = (over = {}) => ({ scope: null, os: null, pick: null, ...freshCursor(), ...over });

const EVENTS = [
  ...["system", "browser"].map((value) => ({ kind: "scope", value })),
  ...["mac", "windows", "android"].map((value) => ({ kind: "os", value })),
  ...["safari", "chrome", "firefox", "edge", "other"].map((value) => ({ kind: "browser", value })),
  { kind: "next" }, { kind: "back" }, { kind: "skip" }, { kind: "toSystem" },
  ...STEPS.map((id) => ({ kind: "strip", id })),
];

/** One event, then the cursor is recorded as visited, the way the page does it. */
function run(s, e, events) {
  return events.reduce((cur, ev) => {
    const next = applyEvent(cur, e, ev);
    return { ...next, visited: [...new Set([...next.visited, stepOf(next, e)])] };
  }, s);
}

/** What the rows show, read apart from the machine: the pressed system and browser, hidden ones from the environment. */
function rowsPressed(s, e) {
  const rows = visibleRows(ctxOf(s, e), stepOf(s, e));
  const os = rows.includes("os") ? (s.os ?? e.uaOs) : e.uaOs;
  const ids = browserTiles(os).map(([id]) => id);
  const browser = rows.includes("browser") && ids.includes(s.pick) ? s.pick : defaultBrowser(os);
  return { rows, os, browser };
}

const TOUCHED = { scope: ["scope"], os: ["os"], browser: ["pick"], toSystem: ["scope"] };

function check(before, after, e, ev) {
  const ctx = ctxOf(after, e);
  const step = stepOf(after, e);
  const label = JSON.stringify({ ev, before, after });
  assert.ok(wizardPath(ctx).includes(step), "the cursor is on the path " + label);
  const strip = stripSteps(ctx, step, new Set(after.visited));
  assert.equal(strip.filter((t) => t.state === "current").length, 1, "one current step " + label);
  const { rows, os, browser } = rowsPressed(after, e);
  if (rows.includes("browser")) assert.ok(browserTiles(shownOs(after, e)).some(([id]) => id === shownBrowser(after, e)), "the pressed browser has a tile " + label);
  const question = ctx.proxyOn && !after.skipped;
  if (e.lan === "router" && question) assert.ok(!rows.includes("scope") && !rows.includes("browser"), "no scope or browser row on a router " + label);
  if (rows.includes("guide")) assert.deepEqual(guideOf(after, e), guideFor(shownScope(after), os, browser, e.lan), "the instruction follows the rows " + label);
  for (const key of ["scope", "os", "pick"]) {
    if (!(TOUCHED[ev.kind] ?? []).includes(key)) assert.equal(after[key], before[key], key + " is not touched by " + ev.kind);
  }
}

function walk(s, e, depth, seen) {
  if (depth === 0) return;
  for (const ev of EVENTS) {
    const next = run(s, e, [ev]);
    check(s, next, e, ev);
    seen.count += 1;
    walk(next, e, depth - 1, seen);
  }
}

describe("wizard machine: chains of events", () => {
  const starts = [
    ["a clean start", state(), env()],
    ["a remembered scope", state({ scope: "system" }), env()],
    ["a remembered browser scope and pick", state({ scope: "browser", pick: "safari" }), env()],
    ["the proxy off", state(), env({ proxyOn: false })],
    ["a router", state(), env({ lan: "router" })],
  ];
  for (const [name, s, e] of starts) {
    it(`given ${name}, then every chain of three events keeps the invariants`, () => {
      const seen = { count: 0 };
      walk(s, e, 3, seen);
      assert.ok(seen.count > EVENTS.length ** 3);
    });
  }
});

describe("wizard machine: the cases of the dossier", () => {
  it("given one browser, Safari, then Set up for all apps, then the instruction is for all apps and has no browser row", () => {
    const past = env({ mark: "browser" });
    const s = run(state(), past, [{ kind: "scope", value: "browser" }, { kind: "browser", value: "safari" }, { kind: "toSystem" }]);
    assert.equal(guideOf(s, past).title, "Set up all apps on macOS");
    assert.equal(stepOf(s, past), "guide");
    assert.ok(!visibleRows(ctxOf(s, env()), "guide").includes("browser"));
  });

  it("given Safari picked on macOS, then Windows: Firefox is pressed, the pick stays, and macOS brings Safari back", () => {
    const answers = state({ scope: "browser", pick: "safari" });
    const win = env({ uaOs: "windows" });
    assert.equal(shownBrowser(answers, win), "firefox");
    assert.equal(answers.pick, "safari");
    assert.equal(shownBrowser(answers, env({ uaOs: "mac" })), "safari");
  });

  it("given one browser, then the system answer is not shown: the detected system is", () => {
    const answers = state({ scope: "browser", os: "windows" });
    assert.equal(shownOs(answers, env()), "mac");
    assert.equal(shownOs({ ...answers, scope: "system" }, env()), "windows");
  });

  it("given remembered answers and a fresh cursor, then the cursor is exit, and past it the instruction with the picked browser", () => {
    const answers = state({ scope: "browser", pick: "firefox" });
    const s = { ...answers, ...freshCursor() };
    assert.equal(stepOf(s, env()), "exit", "no mark: the exit step comes first");
    assert.equal(stepOf(s, env({ mark: "browser" })), "guide");
    assert.equal(shownBrowser(s, env()), "firefox");
  });

  it("given a fresh state, then one browser and Firefox are shown, and a system answer still changes the path", () => {
    const fresh = state();
    assert.equal(ctxOf(fresh, env()).scope, "browser");
    assert.equal(shownBrowser(fresh, env()), "firefox");
    assert.equal(guideOf(fresh, env()).title, "Set up Firefox");
    const system = run(fresh, env(), [{ kind: "scope", value: "system" }]);
    assert.equal(system.scope, "system");
    assert.notEqual(guideOf(system, env()).title, "Set up Firefox");
    assert.equal(run(fresh, env(), [{ kind: "next" }]).scope, null, "no answer is stored without a click");
    assert.equal(stepOf(fresh, env({ mark: "browser" })), "guide", "the default counts as an answer");
  });

  it("given the proxy off and on again, then the cursor is where it was", () => {
    const past = env({ mark: "browser" });
    const s = run(state(), past, [{ kind: "scope", value: "system" }]);
    assert.equal(stepOf(s, past), "guide");
    assert.equal(stepOf(s, env({ proxyOn: false, mark: "browser" })), "scope");
    assert.equal(stepOf(s, past), "guide");
  });

  it("given a pick that the shown system has no tile for, then the instruction is the system default's", () => {
    const answers = state({ scope: "browser", pick: "safari" });
    const g = guideOf(answers, env({ uaOs: "windows" }));
    assert.equal(g.title, "Set up Firefox");
  });
});

describe("wizard machine: the exit step comes first", () => {
  it("given the exit step, then Next opens the first question and settles past the answered rows", () => {
    const e = env();
    const first = run(state({ scope: "system" }), e, [{ kind: "next" }]);
    assert.equal(stepOf(first, e), "guide");
    const fresh = run(state(), e, [{ kind: "next" }]);
    assert.equal(stepOf(fresh, e), "guide");
  });

  it("given the questions page, then Back from the first question goes to exit and the strip returns to the rows", () => {
    const e = env({ mark: "browser" });
    const s = run(state({ scope: "system", visited: ["guide"] }), e, [{ kind: "strip", id: "exit" }]);
    assert.equal(stepOf(s, e), "exit");
    const back = run(s, e, [{ kind: "strip", id: "guide" }]);
    assert.equal(stepOf(back, e), "guide");
  });

  it("given the skipped question, then the path ends on the scope step", () => {
    const e = env({ mark: "browser" });
    const s = run(state(), e, [{ kind: "skip" }]);
    assert.deepEqual(wizardPath(ctxOf(s, e)), ["join", "exit", "scope"]);
    assert.equal(stepOf(s, e), "scope");
  });
});

describe("wizard machine: on a router", () => {
  const router = env({ lan: "router" });

  it("given a router and the system iOS, then the instruction is for connecting an iPhone to the router", () => {
    const s = run(state({ scope: "browser" }), router, [{ kind: "os", value: "ios" }]);
    assert.equal(shownOs(s, router), "ios");
    assert.equal(guideOf(s, router).title, "Connect an iPhone or iPad to the router");
  });

  it("given a router and a fresh cursor, then the cursor is exit, and after the exit step the instruction", () => {
    assert.equal(stepOf(state(), router), "exit");
    assert.equal(stepOf(state(), env({ lan: "router", mark: "browser" })), "guide");
  });

  it("given a router, then the detected system is shown until one is chosen", () => {
    assert.equal(shownOs(state({ scope: "browser" }), router), "mac");
  });
});

describe("the mode step", () => {
  const tenv = env({ tunnel: true });
  const at = (s) => stepOf(s, tenv);

  it("mode_tunnel_then_error_shows_pac", () => {
    const base = state({ scope: "system", os: "windows", at: "mode" });
    const tunnel = applyEvent(base, tenv, { kind: "mode", value: "tunnel" });
    assert.equal(at(tunnel), "mode");
    assert.ok(!wizardPath(ctxOf(tunnel, tenv)).includes("guide"));
    const proxy = applyEvent(tunnel, tenv, { kind: "mode", value: "proxy" });
    assert.equal(at(proxy), "guide");
  });

  it("manual_windows_then_vpn_stays_on_mode", () => {
    const e = env({ tunnel: true });
    let s = state({ at: "scope" });
    for (const ev of [{ kind: "scope", value: "system" }, { kind: "os", value: "windows" }]) s = applyEvent(s, e, ev);
    assert.equal(stepOf(s, e), "mode");
    s = applyEvent(s, e, { kind: "mode", value: "tunnel" });
    assert.equal(stepOf(s, e), "mode");
    assert.equal(applyEvent(s, e, { kind: "next" }).at, "mode", "the last step: next stays");
  });

  it("given Proxy settings, then the next step is the PAC guide", () => {
    const base = state({ scope: "system", os: "windows", at: "mode" });
    assert.equal(at(applyEvent(base, tenv, { kind: "mode", value: "proxy" })), "guide");
  });

  it("given the answers up to os and a tunnel block, then the start is the mode question", () => {
    assert.equal(at(state({ scope: "system", os: "windows", at: "mode" })), "mode");
  });
});
