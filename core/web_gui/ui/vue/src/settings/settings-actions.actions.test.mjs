/* Tests for the Settings form lifecycle actions: reload, dispose, restart, stop and the token actions. */

import { describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { ApiError } from "../core/api.ts";
import { EV_CHANGED } from "../core/bridge.ts";
import { confirmStopText } from "../common/pac-texts.ts";
import { NET_NAME } from "../common/words.ts";
import {
  createSettingsForm,
  editField,
  reloadFresh,
  restartNode,
  onPendingEmpty,
  disposeForm,
  stopNode,
} from "./settings-actions.ts";
import { rotateToken, toggleToken } from "./token-actions.ts";
import { saveBarView } from "./settings-view.ts";
import { SETTINGS_RESTART_STARTED } from "./settings-texts.ts";
import { meta, restartable, setup, plain } from "./settings-actions-test-support.mjs";

describe("reloadFresh", () => {
  it("draft and conflict are empty, one meshtown:changed {what:'config'}, no GET of its own", () => {
    const w = setup({ script: [] });
    editField(w.form, "socks.port", "1");
    w.form.conflict = { rev: 9 };
    reloadFresh(w.form, w.deps);
    assert.deepEqual(plain(w.form.draft), {});
    assert.equal(w.form.conflict, null);
    assert.deepEqual(w.events, [{ what: "config" }]);
    assert.equal(w.calls.length, 0);
  });
});

describe("disposeForm", () => {
  it("clears the message timer and zeroes form.timer", () => {
    const cleared = [];
    const form = createSettingsForm();
    form.timer = 7;
    disposeForm(form, { clearTimer: (id) => cleared.push(id) });
    assert.deepEqual(cleared, [7]);
    assert.equal(form.timer, null);
  });

  it("without a timer it clears nothing", () => {
    const cleared = [];
    disposeForm(createSettingsForm(), { clearTimer: (id) => cleared.push(id) });
    assert.deepEqual(cleared, []);
  });
});

describe("restartNode", () => {
  describe("result", () => {
    it("restarted / failed / skipped", async () => {
      const ok = setup({ script: [() => ({})] });
      assert.equal(await restartNode(ok.form, restartable(ok.store), ok.deps), "restarted");
      const bad = setup({ script: [() => { throw new ApiError(409, "busy", "x"); }] });
      assert.equal(await restartNode(bad.form, restartable(bad.store), bad.deps), "failed");
      const busy = setup({ script: [] });
      busy.form.busy = true;
      assert.equal(await restartNode(busy.form, restartable(busy.store), busy.deps), "skipped");
    });
  });

  describe("success", () => {
    it("POST /api/actions/restart, restartRequested, the text \"Mesh Town is restarting…\" with class saved", async () => {
      const w = setup({ script: [() => ({ restart: true })] });
      await restartNode(w.form, restartable(w.store), w.deps);
      assert.equal(w.calls[0].method, "POST");
      assert.equal(w.calls[0].path, "/api/actions/restart");
      assert.equal(w.form.restartRequested, true);
      assert.deepEqual(plain(w.form.message), { text: SETTINGS_RESTART_STARTED, cls: "saved" });
    });
  });

  describe("failure", () => {
    it("the node's error text, restartRequested not set", async () => {
      const w = setup({ script: [() => { throw new ApiError(409, "busy", "Mesh Town is starting"); }] });
      await restartNode(w.form, restartable(w.store), w.deps);
      assert.equal(w.form.message.text, "Couldn't restart Mesh Town: Mesh Town is starting");
      assert.equal(w.form.message.cls, "field-error-text");
      assert.equal(w.form.restartRequested, false);
    });

    it("an error without text — \"Couldn't restart Mesh Town — try again\"", async () => {
      const w = setup({ script: [() => { throw Object.assign(new Error(""), { code: "x" }); }] });
      await restartNode(w.form, restartable(w.store), w.deps);
      assert.equal(w.form.message.text, "Couldn't restart Mesh Town — try again");
    });
  });

  describe("response after restart_pending has emptied", () => {
    it("the bar does not show \"Mesh Town is restarting\"", async () => {
      const w = setup({ script: [() => ({ restart: true })] });
      w.store.configMeta = meta({ restart_pending: [] });
      await restartNode(w.form, restartable(w.store), w.deps);
      const view = saveBarView({
        dirty: false,
        meta: w.store.configMeta,
        configFile: null,
        requested: w.form.restartRequested,
        busy: w.form.busy,
        message: w.form.message,
      });
      assert.equal(view.messageShown, "");
    });
  });
});

describe("onPendingEmpty", () => {
  it("resets restartRequested and clears the text \"Mesh Town is restarting\"", () => {
    const form = createSettingsForm();
    form.restartRequested = true;
    form.message = { text: SETTINGS_RESTART_STARTED, cls: "saved" };
    onPendingEmpty(form);
    assert.equal(form.restartRequested, false);
    assert.equal(form.message.text, "");
  });

  it("does not touch someone else's text (\"Saved. Takes effect…\")", () => {
    const form = createSettingsForm();
    form.restartRequested = true;
    form.message = { text: "Saved. The change takes effect after Mesh Town restarts.", cls: "saved" };
    onPendingEmpty(form);
    assert.equal(form.message.text, "Saved. The change takes effect after Mesh Town restarts.");
  });
});

describe("stopNode", () => {
  it("confirm → false: 0 requests, no events", async () => {
    const w = setup({ script: [], confirm: false });
    await stopNode(w.form, w.deps);
    assert.equal(w.calls.length, 0);
    assert.equal(w.form.message.text, "");
    assert.deepEqual(w.events, []);
  });

  it("confirm asks about stopping the node", async () => {
    const w = setup({ script: [], confirm: false });
    await stopNode(w.form, w.deps);
    assert.ok(w.confirms[0].startsWith("Stop " + NET_NAME + "?"));
  });

  it("confirm: without facts — the text of the default outcome", async () => {
    const w = setup({ script: [], confirm: false });
    await stopNode(w.form, w.deps);
    assert.equal(w.confirms.length, 1);
    assert.equal(w.confirms[0], confirmStopText({ strict: false, vpn: false }));
  });

  it("confirm: with the facts strict and vpn — their text", async () => {
    const w = setup({ script: [], confirm: false });
    await stopNode(w.form, w.deps, { strict: true, vpn: true });
    assert.equal(w.confirms[0], confirmStopText({ strict: true, vpn: true }));
    assert.ok(w.confirms[0].includes("Apps in the virtual network stay offline"));
  });

  it("success: POST /api/actions/stop, events stopping then stopped", async () => {
    const w = setup({ script: [() => ({})] });
    assert.equal(await stopNode(w.form, w.deps), true);
    assert.equal(w.calls[0].method, "POST");
    assert.equal(w.calls[0].path, "/api/actions/stop");
    assert.deepEqual(w.events, [{ what: "stopping" }, { what: "stopped" }]);
  });

  it("confirmed: the stopping event goes out before the stop request", async () => {
    // given: events and requests recorded into one list
    const w = setup({ script: [() => ({})] });
    const order = [];
    w.target.addEventListener(EV_CHANGED, (ev) => order.push("event:" + ev.detail.what));
    const api = w.deps.api;
    w.deps.api = (method, path, body) => (order.push("api:" + method + " " + path), api(method, path, body));
    // when
    await stopNode(w.form, w.deps);
    // then
    assert.ok(order.indexOf("event:stopping") >= 0, "no stopping event");
    assert.ok(
      order.indexOf("event:stopping") < order.indexOf("api:POST /api/actions/stop"),
      "stopping must precede the request, got " + order.join(", "),
    );
  });

  it("declined: no events and no requests", async () => {
    const w = setup({ script: [], confirm: false });
    assert.equal(await stopNode(w.form, w.deps), false);
    assert.deepEqual(w.events, []);
    assert.equal(w.calls.length, 0);
  });

  it("node failure — the line \"Couldn't stop Mesh Town: …\", events stopping then state, no stopped", async () => {
    const w = setup({ script: [() => { throw new ApiError(500, "x", "Node failure"); }] });
    assert.equal(await stopNode(w.form, w.deps), false);
    assert.deepEqual(w.events, [{ what: "stopping" }, { what: "state" }]);
    assert.deepEqual(plain(w.form.message), { text: "Couldn't stop Mesh Town: node failure", cls: "field-error-text" });
  });

  it("failure without text — \"— try again\"", async () => {
    const w = setup({ script: [() => { throw Object.assign(new Error(""), { code: "x" }); }] });
    await stopNode(w.form, w.deps);
    assert.equal(w.form.message.text, "Couldn't stop Mesh Town — try again");
  });
});

describe("rotateToken", () => {
  it("confirm → false: 0 requests, token not written", async () => {
    const w = setup({ script: [], confirm: false });
    await rotateToken(w.form, w.deps);
    assert.equal(w.calls.length, 0);
    assert.deepEqual(w.tokens, []);
  });

  it("confirm warns that old links will stop working", async () => {
    const w = setup({ script: [], confirm: false });
    await rotateToken(w.form, w.deps);
    assert.equal(w.confirms[0], "Old links to this page stop working at once. Every other browser that is signed in must sign in again. Scripts that use the old token stop working. This page stays signed in. Continue?");
  });

  it("computer: the new token stays in the form, nothing goes to storage", async () => {
    const w = setup({ script: [() => ({ token: "new-tok" })] });
    await rotateToken(w.form, w.deps);
    assert.deepEqual(w.tokens, []);
    assert.equal(w.form.token, "new-tok");
    assert.equal(w.form.newToken, "new-tok");
  });

  it("phone app: POST /api/token/rotate, setToken with the new token, token revealed, the text \"New token…\"", async () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 MeshTownApp/Android" });
    const w = setup({ script: [() => ({ token: "new-tok" })] });
    await rotateToken(w.form, w.deps);
    assert.equal(w.calls[0].path, "/api/token/rotate");
    assert.deepEqual(w.tokens, ["new-tok"]);
    assert.equal(w.form.tokenRevealed, true);
    assert.deepEqual(plain(w.form.message), { text: "Mesh Town made a new token and now uses it", cls: "saved" });
  });

  it("rotation failure: token unchanged, nothing written, token not revealed", async () => {
    const w = setup({ script: [() => { throw new ApiError(500, "x", "token not changed: disk full"); }] });
    assert.equal(await rotateToken(w.form, w.deps), false);
    assert.deepEqual(w.tokens, []);
    assert.equal(w.form.tokenRevealed, false);
    assert.deepEqual(plain(w.form.message), { text: "Token not changed: disk full", cls: "field-error-text" });
  });

  it("failure without text — \"Couldn't replace the token — try again\"", async () => {
    const w = setup({ script: [() => { throw Object.assign(new Error(""), { code: "x" }); }] });
    await rotateToken(w.form, w.deps);
    assert.equal(w.form.message.text, "Couldn't replace the token — try again");
  });

  it("a response without a token — nothing changes", async () => {
    const w = setup({ script: [() => ({})] });
    await rotateToken(w.form, w.deps);
    assert.deepEqual(w.tokens, []);
    assert.equal(w.form.tokenRevealed, false);
    assert.equal(w.form.message.text, "Couldn't replace the token — try again");
  });
});

describe("toggleToken", () => {
  it("shows and hides", () => {
    const form = createSettingsForm();
    const deps = { getToken: () => "tok" };
    toggleToken(form, deps);
    assert.equal(form.tokenRevealed, true);
    toggleToken(form, deps);
    assert.equal(form.tokenRevealed, false);
  });
});
