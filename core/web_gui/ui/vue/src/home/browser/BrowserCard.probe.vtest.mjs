/* The "browser connected" line of the browser card: not connected, connected (folded), unknown (the card as before). */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { BROWSER_CONNECT, BROWSER_CONNECTED, BROWSER_NOT_CONNECTED, BROWSER_SETUP_HIDE, BROWSER_SETUP_SHOW } from "./browser-probe-texts.ts";
import { createStore, STORE_KEY } from "../../core/store.ts";
import { applySnapshot } from "../../testing/snapshot.mjs";
import { baseConfig, baseState } from "../../testing/section.mjs";
import BrowserCard from "./BrowserCard.vue";
import { browserProbe, resetBrowserProbe } from "./use-browser-probe.ts";

const PROXY_ON = { socks: { enabled: true, listen: "127.0.0.1:1080", pac_url: "http://127.0.0.1:1081/proxy.pac" } };
let mounted;

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("meshtown.proxyScope", "system");
  resetBrowserProbe();
});
afterEach(() => {
  mounted.wrapper.unmount();
  resetBrowserProbe();
});

describe("BrowserCard probe line", () => {
  it("not_connected_shows_line_and_button", async () => {
    const { wrapper } = await mountWith("not-connected");
    const status = wrapper.get("#browser-status");
    expect(status.attributes("role")).toBe("status");
    expect(status.text()).toContain(BROWSER_NOT_CONNECTED);
    expect(wrapper.get("#home-proxy").element.querySelector(".stack, [class*=stack]").firstElementChild.id).toBe("browser-status");
    expect(wrapper.find("#pac-row").exists()).toBe(true);
    const button = wrapper.get("#browser-connect");
    expect(button.text()).toBe(BROWSER_CONNECT);
    await button.trigger("click");
    expect(localStorage.getItem("meshtown.homeSetup")).toBe("browser");
  });

  it("connected_collapses_to_line", async () => {
    const { wrapper } = await mountWith("connected");
    expect(wrapper.get("#browser-status").text()).toContain(BROWSER_CONNECTED);
    expect(wrapper.find("#pac-row").exists()).toBe(false);
    expect(wrapper.find("#browser-connect").exists()).toBe(false);
  });

  it("show_setup_expands_and_hide_collapses", async () => {
    const { wrapper } = await mountWith("connected");
    const toggle = wrapper.get("#browser-setup-toggle");
    expect(toggle.text()).toBe(BROWSER_SETUP_SHOW);
    expect(toggle.attributes("aria-expanded")).toBe("false");
    await toggle.trigger("click");
    expect(wrapper.find("#pac-row").exists()).toBe(true);
    expect(wrapper.get("#browser-setup-toggle").text()).toBe(BROWSER_SETUP_HIDE);
    expect(wrapper.get("#browser-setup-toggle").attributes("aria-expanded")).toBe("true");
    await wrapper.get("#browser-setup-toggle").trigger("click");
    expect(wrapper.find("#pac-row").exists()).toBe(false);
  });

  it("unknown_leaves_the_card_as_before", async () => {
    const { wrapper } = await mountWith("unknown");
    expect(wrapper.find("#browser-status").exists()).toBe(false);
    expect(wrapper.find("#pac-row").exists()).toBe(true);
  });
});

// The probe state is set before the mount; the first check on mount is held off by the 15 s gap.
async function mountWith(result) {
  const store = createStore();
  applySnapshot(store, { state: baseState(PROXY_ON), config: baseConfig(), configRev: 1 });
  browserProbe.state = result;
  browserProbe.checkedAt = Date.now();
  const wrapper = mount(BrowserCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  await flushPromises();
  return (mounted = { wrapper, store });
}
