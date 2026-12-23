/* "Overview" with the VPN on: the state panel names the apps the VPN carries. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import * as actions from "./tunnel-actions.ts";
import { createStore, STORE_KEY } from "../core/store.ts";
import { applySnapshot } from "../testing/snapshot.mjs";
import { baseConfig, baseState, PEER_FULL } from "../testing/section.mjs";
import { WINDOWS_EDGE } from "../testing/wizard.mjs";
import HomeSection from "./HomeSection.vue";

let wrapper;

afterEach(() => {
  wrapper?.unmount();
  Reflect.deleteProperty(navigator, "userAgent");
});

function show(mode, status = "on") {
  localStorage.clear();
  localStorage.setItem("meshtown.homeSetup", "done");
  Object.defineProperty(navigator, "userAgent", { value: WINDOWS_EDGE, configurable: true });
  const exit = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", active: true };
  const state = baseState({
    route: { state: "exit", exits: [exit] },
    tunnel: { enabled: true, status, iface: "mesh0", error: null },
    socks: { enabled: true, listen: "127.0.0.1:1080" },
  });
  const store = createStore();
  applySnapshot(store, { state, config: baseConfig({ tunnel: { available: true, apps_mode: mode, apps: [] } }), configRev: 1 });
  wrapper = mount(HomeSection, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  return wrapper;
}

describe("Overview panel with the VPN on", () => {
  it("all apps", () => expect(show("all").get("#route-state").text()).toBe("All apps connect through peer-one"));
  it("selected apps", () => expect(show("selected").get("#route-state").text()).toBe("The chosen apps connect through peer-one"));
  it("the VPN is off: the browser wording", () => expect(show("all", "off").get("#route-state").text()).toBe("In the browser, sites open through peer-one"));
});

// The VPN tile is chosen (remembered mode) and the VPN is not running: the panel itself offers the switch.
function showWanted(status, extra = {}, withExit = true) {
  const w = show("all", status);
  w.unmount();
  localStorage.setItem("meshtown.proxyMode", "tunnel");
  localStorage.setItem("meshtown.proxyScope", "system");
  const exit = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", active: true };
  const state = baseState({
    route: withExit ? { state: "exit", exits: [exit] } : { state: "direct", exits: [] },
    tunnel: { enabled: false, status, iface: null, error: null, ...extra },
    socks: { enabled: true, listen: "127.0.0.1:1080" },
  });
  const store = createStore();
  applySnapshot(store, { state, config: baseConfig({ tunnel: { available: true, apps_mode: "all", apps: [] } }), configRev: 1 });
  wrapper = mount(HomeSection, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  return wrapper;
}

describe("Overview panel with the VPN tile chosen and the VPN not running", () => {
  it("off: orange, the button turns the VPN on", async () => {
    const w = showWanted("off");
    expect(w.get(".state-panel").classes()).toContain("with-ring");
    expect(w.get("#route-state").text()).toBe("The virtual network is off — only apps with the proxy in their settings go through Mesh Town");
    expect(w.get(".state-sub").text()).toBe("Turn it on to send apps through peer-one.");
    const spy = vi.spyOn(actions, "setTunnel").mockResolvedValue("");
    expect(w.get("#state-vpn-on").text()).toBe("Turn on the virtual network");
    await w.get("#state-vpn-on").trigger("click");
    expect(spy).toHaveBeenCalledWith(expect.anything(), true);
    spy.mockRestore();
  });

  it("without an exit the sub line says to choose one", () => {
    expect(showWanted("off", {}, false).get(".state-sub").text()).toBe("Turn it on. Then choose an exit below.");
  });

  it("starting: busy with a spinner and no button", () => {
    const w = showWanted("starting");
    expect(w.get("#route-state").text()).toBe("Turning on the virtual network…");
    expect(w.find(".state-spinner").exists()).toBe(true);
    expect(w.find("#state-vpn-on").exists()).toBe(false);
    expect(w.find("#state-vpn-cancel").exists()).toBe(true);
  });

  it("error: red, \"Try again\"", () => {
    const w = showWanted("error", { error: "denied" });
    expect(w.get("#route-state").text()).toBe("Couldn't turn on the virtual network");
    expect(w.get("#state-vpn-on").text()).toBe("Try again");
    expect(w.get(".state-panel").classes()).toContain("ring-level-red");
  });
});

describe("the power block beside the panel", () => {
  it("VPN tile, network off: one turn-on button on the page, no power block", () => {
    const w = showWanted("off");
    expect(w.findAll("#state-vpn-on")).toHaveLength(1);
    expect(w.find("#tunnel-turn-on").exists()).toBe(false);
    expect(w.find("#vpn-power").exists()).toBe(false);
  });

  it("network on: the power block stays", () => {
    expect(show("all", "on").find("#vpn-power").exists()).toBe(true);
  });
});

describe("turn-on click while an older poll answer is still the state", () => {
  it("keeps \"Turning on\" after the write until the node reports it, with no flash of \"off\"", async () => {
    const w = showWanted("off");
    const spy = vi.spyOn(actions, "setTunnel").mockResolvedValue("");
    await w.get("#state-vpn-on").trigger("click");
    await flushPromises();
    expect(w.get("#route-state").text()).toBe("Turning on the virtual network…");
    expect(w.find("#state-vpn-on").exists()).toBe(false);
    spy.mockRestore();
  });
});
