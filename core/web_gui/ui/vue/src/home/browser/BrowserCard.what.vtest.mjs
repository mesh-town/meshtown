/* The Overview card asks the same question as the wizard: two tiles, on Windows or macOS with an available VPN three;
 * the VPN tile shows the VPN panel instead of the proxy address, and the repair banner stays where the VPN is not offered. */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { PAC_INTRO } from "../../common/pac-texts.ts";
import { createStore, STORE_KEY } from "../../core/store.ts";
import { applySnapshot } from "../../testing/snapshot.mjs";
import { baseConfig, baseState } from "../../testing/section.mjs";
import { LINUX_FIREFOX, WINDOWS_EDGE } from "../../testing/wizard.mjs";
import BrowserCard from "./BrowserCard.vue";
import { HOME_CARD_TITLE_VPN } from "../home-card-texts.ts";

const SOCKS = { enabled: true, listen: "127.0.0.1:1080", pac_url: "http://127.0.0.1:1080/proxy.pac" };
const tunnel = (status, extra = {}) => ({ enabled: status === "on", status, iface: null, error: null, ...extra });
let mounted;

beforeEach(() => localStorage.clear());
afterEach(() => {
  mounted.unmount();
  Reflect.deleteProperty(navigator, "userAgent");
});

function mountCard({ ua = WINDOWS_EDGE, status = "off", available = true, extra } = {}) {
  Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });
  const store = createStore();
  applySnapshot(store, { state: baseState({ socks: SOCKS, tunnel: tunnel(status, extra) }), config: baseConfig({ tunnel: { available } }), configRev: 1 });
  return (mounted = mount(BrowserCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } }));
}

const tileIds = (w) => w.findAll("#scope-seg .btn").map((b) => b.attributes("id"));
const pressed = (w) => w.findAll("#scope-seg .btn").filter((b) => b.attributes("aria-pressed") === "true").map((b) => b.attributes("id"));

describe("BrowserCard > the one question", () => {
  it("Windows and an available VPN: three tiles and the new heading", () => {
    const w = mountCard();
    expect(tileIds(w)).toEqual(["scope-browser", "scope-system", "scope-tunnel"]);
    expect(w.get("#home-proxy-title").text()).toBe(HOME_CARD_TITLE_VPN);
    expect(HOME_CARD_TITLE_VPN).toBe("How this computer uses Mesh Town");
  });

  it("another system of the page: the tiles follow the node", () => {
    const w = mountCard({ ua: LINUX_FIREFOX });
    expect(tileIds(w)).toEqual(["scope-browser", "scope-system", "scope-tunnel"]);
    expect(w.get("#home-proxy-title").text()).toBe(HOME_CARD_TITLE_VPN);
  });

  it("the VPN tile shows the VPN panel and no proxy address", async () => {
    const w = mountCard();
    await w.get("#scope-tunnel").trigger("click");
    expect(w.find("#vpn-power").exists()).toBe(false); // the state panel above carries the turn-on button
    expect(w.find("#pac-url-text").exists()).toBe(false);
    expect(pressed(w)).toEqual(["scope-tunnel"]);
  });

  it("the proxy tile shows the address and no VPN panel", async () => {
    const w = mountCard();
    await w.get("#scope-tunnel").trigger("click");
    await w.get("#scope-system").trigger("click");
    expect(w.find("#pac-url-text").exists()).toBe(true);
    expect(w.find("#vpn-power").exists()).toBe(false);
    expect(pressed(w)).toEqual(["scope-system"]);
  });

  it("the VPN is on and no mode chosen yet: the VPN tile is chosen", () => {
    const w = mountCard({ status: "on" });
    expect(pressed(w)).toEqual(["scope-tunnel"]);
    expect(w.find("#vpn-power").exists()).toBe(true);
  });

  it("the browser tile after the VPN is on: the browser steps, not the VPN", async () => {
    const w = mountCard({ status: "on" });
    await w.get("#scope-browser").trigger("click");
    expect(pressed(w)).toEqual(["scope-browser"]);
    expect(w.find("#vpn-power").exists()).toBe(false);
  });

  it("after the form is recreated with the VPN off, the VPN tile is still chosen and the power block stays quiet", async () => {
    const w = mountCard();
    await w.get("#scope-tunnel").trigger("click");
    await w.vm.$nextTick();
    expect(localStorage.getItem("meshtown.proxyMode")).toBe("tunnel");
    mounted.unmount();
    const again = mountCard();
    expect(pressed(again)).toEqual(["scope-tunnel"]);
    expect(again.find("#vpn-power").exists()).toBe(false);
  });

  it("before a tile is chosen: only the tiles, no address and no proxy intro", () => {
    const w = mountCard({ ua: LINUX_FIREFOX });
    expect(pressed(w)).toEqual([]);
    for (const id of ["#pac-url-text", "#proxy-hint", "#vpn-power"]) expect(w.find(id).exists(), id).toBe(false);
  });

  it("the VPN is not available: no VPN tile, the repair banner is still there", () => {
    const w = mountCard({ available: false, status: "needs_repair" });
    expect(tileIds(w)).toEqual(["scope-browser", "scope-system"]);
    expect(w.find("#tunnel-repair-banner").exists()).toBe(true);
  });
  it("the proxy intro line is there only with a browser tile; the VPN tile has none", async () => {
    const w = mountCard();
    expect(w.find("#proxy-hint").exists()).toBe(false);
    await w.get("#scope-system").trigger("click");
    expect(w.get("#proxy-hint").text()).toBe(PAC_INTRO);
    await w.get("#scope-tunnel").trigger("click");
    expect(w.find("#proxy-hint").exists()).toBe(false);
  });

  it("the VPN tile names administrator rights only while the VPN is off", () => {
    expect(mountCard({ status: "off" }).get("#scope-tunnel").text()).toContain("Administrator rights required.");
    mounted.unmount();
    expect(mountCard({ status: "on" }).get("#scope-tunnel").text()).not.toContain("Administrator rights");
  });
});
