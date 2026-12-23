/* A refused administrator prompt in the power block: "off" with the rights line, no "Try again", one "off" write per page. */

import { flushPromises, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as actions from "../../home/tunnel-actions.ts";
import { STORE_KEY } from "../../core/store.ts";
import { applySnapshot } from "../../testing/snapshot.mjs";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import { HOME_VPN_REFUSED_SUB } from "../../home/home-card-texts.ts";
import AppsSection from "../../apps/AppsSection.vue";
import VpnPower from "./VpnPower.vue";

const REFUSED = "the administrator prompt was refused";
const CONFIG = baseConfig({ tunnel: { available: true, apps_mode: "all", apps: [] } });
const tunnel = (extra) => ({ enabled: false, status: "off", iface: null, error: null, ...extra });
const REFUSED_TUNNEL = tunnel({ enabled: true, status: "error", error: REFUSED });
let wrappers = [];
let spy;

afterEach(() => {
  wrappers.forEach((w) => w.unmount());
  wrappers = [];
  spy?.mockRestore();
});

function show(Component, t, props = { context: "apps" }) {
  spy = vi.spyOn(actions, "setTunnel").mockResolvedValue("");
  const page = mountSection(Component, { props, state: baseState({ tunnel: t }), config: CONFIG });
  wrappers.push(page.wrapper);
  return page;
}

const offAfterWrite = (store, rev) => applySnapshot(store, { state: baseState({ tunnel: tunnel({}) }), config: CONFIG, configRev: rev });
const offWrites = () => spy.mock.calls.filter((c) => c[1] === false);

function expectRefusedBlock(w) {
  expect(w.get("#vpn-power").attributes("data-state")).toBe("off");
  expect(w.get(".vpn-power__note").text()).toBe(HOME_VPN_REFUSED_SUB);
  expect(w.get("#tunnel-turn-on").text()).toBe("Turn on the virtual network");
}

describe("VpnPower after a refused prompt", () => {
  it("apps block: off with the rights line and one off write", async () => {
    const { wrapper } = show(VpnPower, REFUSED_TUNNEL);
    await flushPromises();
    expectRefusedBlock(wrapper);
    expect(offWrites()).toHaveLength(1);
  });

  it("the rights line stays after the node reports off", async () => {
    const { wrapper, store } = show(VpnPower, REFUSED_TUNNEL, { context: "home" });
    await flushPromises();
    offAfterWrite(store, 2);
    await flushPromises();
    expectRefusedBlock(wrapper);
    expect(offWrites()).toHaveLength(1);
  });

  it("the Apps tab shows the rights line", async () => {
    const { wrapper } = show(AppsSection, REFUSED_TUNNEL, {});
    await flushPromises();
    expectRefusedBlock(wrapper);
  });

  it("two blocks on one page write off once", async () => {
    const { store } = show(VpnPower, REFUSED_TUNNEL);
    const second = mount(VpnPower, { props: { context: "home" }, attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
    wrappers.push(second);
    await flushPromises();
    expectRefusedBlock(second);
    expect(offWrites()).toHaveLength(1);
  });

  it("turn on clears the rights line", async () => {
    const { wrapper, store } = show(VpnPower, REFUSED_TUNNEL);
    await flushPromises();
    offAfterWrite(store, 2);
    await flushPromises();
    await wrapper.get("#tunnel-turn-on").trigger("click");
    await flushPromises();
    expect(spy).toHaveBeenLastCalledWith(expect.anything(), true);
    expect(wrapper.text()).not.toContain(HOME_VPN_REFUSED_SUB);
  });

  it("the node starts again: the rights line goes", async () => {
    const { wrapper, store } = show(VpnPower, REFUSED_TUNNEL);
    await flushPromises();
    applySnapshot(store, { state: baseState({ tunnel: tunnel({ enabled: true, status: "starting" }) }), config: CONFIG, configRev: 2 });
    await flushPromises();
    offAfterWrite(store, 3);
    await flushPromises();
    expect(wrapper.text()).not.toContain(HOME_VPN_REFUSED_SUB);
  });

  it("the node wrote off itself: the rights line and no write", async () => {
    const { wrapper } = show(VpnPower, tunnel({ enabled: false, status: "error", error: REFUSED }));
    await flushPromises();
    expectRefusedBlock(wrapper);
    expect(spy).not.toHaveBeenCalled();
  });

  it("another error stays an error with Try again", async () => {
    const { wrapper } = show(VpnPower, tunnel({ enabled: true, status: "error", error: "denied" }));
    await flushPromises();
    expect(wrapper.get("#vpn-power").attributes("data-state")).toBe("error");
    expect(wrapper.get("#tunnel-turn-on").text()).toBe("Try again");
    expect(offWrites()).toHaveLength(0);
  });
});
