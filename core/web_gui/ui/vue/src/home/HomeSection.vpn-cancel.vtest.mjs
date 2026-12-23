/* The VPN tile is chosen: "Cancel" while the VPN starts, and the panel after a refused administrator prompt. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import * as actions from "./tunnel-actions.ts";
import { createStore, STORE_KEY } from "../core/store.ts";
import { applySnapshot } from "../testing/snapshot.mjs";
import { baseConfig, baseState, PEER_FULL } from "../testing/section.mjs";
import { WINDOWS_EDGE } from "../testing/wizard.mjs";
import { HOME_VPN_REFUSED_SUB } from "./home-card-texts.ts";
import HomeSection from "./HomeSection.vue";

const REFUSED = "the administrator prompt was refused";
let wrapper;
let spy;

afterEach(() => {
  wrapper?.unmount();
  spy?.mockRestore();
  Reflect.deleteProperty(navigator, "userAgent");
});

function showWanted(status, tunnel = {}) {
  localStorage.clear();
  localStorage.setItem("meshtown.homeSetup", "done");
  localStorage.setItem("meshtown.proxyMode", "tunnel");
  localStorage.setItem("meshtown.proxyScope", "system");
  Object.defineProperty(navigator, "userAgent", { value: WINDOWS_EDGE, configurable: true });
  const exit = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", active: true };
  const state = baseState({
    route: { state: "exit", exits: [exit] },
    tunnel: { enabled: false, status, iface: null, error: null, ...tunnel },
    socks: { enabled: true, listen: "127.0.0.1:1080" },
  });
  const store = createStore();
  applySnapshot(store, { state, config: baseConfig({ tunnel: { available: true, apps_mode: "all", apps: [] } }), configRev: 1 });
  spy = vi.spyOn(actions, "setTunnel").mockResolvedValue("");
  wrapper = mount(HomeSection, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  return { w: wrapper, store, state };
}

function expectRefusedPanel(w) {
  expect(w.get("#route-state").text()).toBe("The virtual network is off — apps connect directly");
  expect(w.get(".state-sub").text()).toBe(HOME_VPN_REFUSED_SUB);
  expect(w.get("#state-vpn-on").text()).toBe("Turn on the virtual network");
  expect(w.get(".state-panel").classes()).not.toContain("ring-level-red");
}

describe("cancel and refusal of the VPN turn-on", () => {
  it("starting: \"Cancel\" turns the wish off", async () => {
    const { w } = showWanted("starting", { enabled: true });
    expect(w.get("#state-vpn-cancel").text()).toBe("Cancel");
    expect(w.find("#state-vpn-on").exists()).toBe(false);
    await w.get("#state-vpn-cancel").trigger("click");
    expect(spy).toHaveBeenCalledWith(expect.anything(), false);
  });

  it("refused prompt: off panel with the rights line", async () => {
    const { w, store, state } = showWanted("error", { enabled: true, error: REFUSED });
    await flushPromises();
    expectRefusedPanel(w);
    applySnapshot(store, { state: { ...state, tunnel: { ...state.tunnel } }, config: baseConfig({ tunnel: { available: true, apps_mode: "all", apps: [] } }), configRev: 2 });
    await flushPromises();
    expect(spy.mock.calls.filter((c) => c[1] === false)).toHaveLength(1);
  });

  it("refused prompt with the strict-mode note", async () => {
    const { w } = showWanted("error", { enabled: true, error: REFUSED + "; strict mode keeps apps offline" });
    await flushPromises();
    expectRefusedPanel(w);
  });

  it("other error stays red with \"Try again\"", async () => {
    const { w } = showWanted("error", { enabled: true, error: "denied" });
    await flushPromises();
    expect(w.get(".state-panel").classes()).toContain("ring-level-red");
    expect(w.get("#state-vpn-on").text()).toBe("Try again");
    expect(spy).not.toHaveBeenCalled();
  });

  it("refused text with the wish already off: the rights line and no second write", async () => {
    const { w } = showWanted("error", { enabled: false, error: REFUSED });
    await flushPromises();
    expect(spy).not.toHaveBeenCalled();
    expect(w.text()).toContain(HOME_VPN_REFUSED_SUB);
  });

  it("turn on after a refusal clears the rights line", async () => {
    const { w } = showWanted("error", { enabled: true, error: REFUSED });
    await flushPromises();
    await w.get("#state-vpn-on").trigger("click");
    await flushPromises();
    expect(spy).toHaveBeenLastCalledWith(expect.anything(), true);
    expect(w.text()).not.toContain(HOME_VPN_REFUSED_SUB);
  });

  it("Cancel while settling: the off panel comes back at once", async () => {
    const { w } = showWanted("off", { enabled: false });
    await w.get("#state-vpn-on").trigger("click");
    await flushPromises();
    expect(w.find(".state-spinner").exists()).toBe(true);
    await w.get("#state-vpn-cancel").trigger("click");
    await flushPromises();
    expect(w.find(".state-spinner").exists()).toBe(false);
    expect(w.get("#state-vpn-on").text()).toBe("Turn on the virtual network");
    expect(spy).toHaveBeenLastCalledWith(expect.anything(), false);
  });

  it.each([["", "ok"], ["denied", "denied"]])("Cancel while the turn-on write is in flight: no spinner comes back (%s)", async (answer) => {
    const { w } = showWanted("off", { enabled: false });
    let resolveOn;
    spy.mockImplementationOnce(() => new Promise((r) => { resolveOn = r; }));
    await w.get("#state-vpn-on").trigger("click");
    await w.get("#state-vpn-cancel").trigger("click");
    resolveOn(answer);
    await flushPromises();
    expect(w.find(".state-spinner").exists()).toBe(false);
    expect(w.get(".state-panel").classes()).not.toContain("ring-level-red");
    expect(w.get("#state-vpn-on").text()).toBe("Turn on the virtual network");
  });

  it("the rights line goes once the node starts again", async () => {
    const { w, store, state } = showWanted("error", { enabled: true, error: REFUSED });
    await flushPromises();
    const config = baseConfig({ tunnel: { available: true, apps_mode: "all", apps: [] } });
    applySnapshot(store, { state: { ...state, tunnel: { enabled: true, status: "on", iface: "utun4", error: null } }, config, configRev: 2 });
    await flushPromises();
    applySnapshot(store, { state: { ...state, tunnel: { enabled: false, status: "off", iface: null, error: null } }, config, configRev: 3 });
    await flushPromises();
    expect(w.text()).not.toContain(HOME_VPN_REFUSED_SUB);
    expect(spy.mock.calls.filter((c) => c[1] === false)).toHaveLength(1);
  });
});
