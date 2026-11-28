/* The tunnel switch on the node page: off, starting, needs-repair; a click writes `tunnel.enabled`. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import TunnelToggle from "./TunnelToggle.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let mounted;
afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
});

const tunnel = (over) => ({ enabled: false, status: "off", iface: null, error: null, ...over });
const mountToggle = (t) => (mounted = mountSection(TunnelToggle, { state: baseState(t ? { tunnel: t } : {}), config: baseConfig({ tunnel: { available: true } }) }));
const mountUnavailable = (t) => (mounted = mountSection(TunnelToggle, { state: baseState({ tunnel: t }), config: baseConfig({ tunnel: { available: false } }) }));

describe("TunnelToggle", () => {
  it("off: an unchecked enabled switch and the note that rights are asked once", () => {
    const { wrapper } = mountToggle(tunnel());
    expect(wrapper.get("#tunnel-switch").element.checked).toBe(false);
    expect(wrapper.get("#tunnel-switch").element.disabled).toBe(false);
    expect(wrapper.get("#tunnel-note").text()).toMatch(/once/);
    expect(wrapper.get(".exit-label-text").text()).toBe("Virtual network");
    expect(wrapper.find("#tunnel-repair-banner").exists()).toBe(false);
  });

  it("starting: the switch is disabled and the state says what is awaited", () => {
    const { wrapper } = mountToggle(tunnel({ enabled: true, status: "starting" }));
    expect(wrapper.get("#tunnel-switch").element.disabled).toBe(true);
    expect(wrapper.get("#tunnel-state").text()).toBe("Turning on… If the system asks, allow it.");
  });

  it("needs_repair: the banner with Repair posts to the repair route", async () => {
    api.mockResolvedValue(null);
    const { wrapper } = mountToggle(tunnel({ status: "needs_repair" }));
    expect(wrapper.get("#tunnel-repair-banner").text()).toContain("Mesh Town did not restore your network settings after its previous run.");
    await wrapper.get("#tunnel-repair").trigger("click");
    await flushPromises();
    expect(api).toHaveBeenCalledWith("POST", "/api/tunnel/repair");
  });

  it("hidden when the VPN is not available", () => {
    const { wrapper } = mountUnavailable(tunnel());
    expect(wrapper.find("#tunnel-switch").exists()).toBe(false);
  });

  it("repair banner stays when not available", () => {
    const { wrapper } = mountUnavailable(tunnel({ status: "needs_repair" }));
    expect(wrapper.find("#tunnel-repair-banner").exists()).toBe(true);
    expect(wrapper.find("#tunnel-switch").exists()).toBe(false);
  });

  it("no tunnel block: nothing is rendered", () => {
    const { wrapper } = mountToggle(null);
    expect(wrapper.find("#tunnel-toggle").exists()).toBe(false);
  });
});

describe("TunnelToggle apps summary", () => {
  it("home_shows_apps_summary_not_editor", () => {
    const { wrapper } = mountToggle(tunnel({ enabled: true, status: "on" }));
    expect(wrapper.find("#app-list").exists()).toBe(false);
    expect(wrapper.get("#tunnel-apps-summary").text()).toContain("All apps");
    expect(wrapper.get("#tunnel-apps-summary a").attributes("href")).toBe("#apps");
  });
});

describe("TunnelToggle apps summary by mode", () => {
  const mountMode = (apps_mode, apps) => (mounted = mountSection(TunnelToggle, { state: baseState({ tunnel: tunnel() }), config: baseConfig({ tunnel: { available: true, apps_mode, apps } }) }));
  it("selected_with_empty_list_says_no_apps_chosen", () => {
    const { wrapper } = mountMode("selected", []);
    expect(wrapper.get("#tunnel-apps-summary").text()).toMatch(/^No apps chosen/);
  });
  it("all_with_empty_list_says_all_apps", () => {
    const { wrapper } = mountMode("all", []);
    expect(wrapper.get("#tunnel-apps-summary").text()).toMatch(/^All apps/);
  });
});

describe("TunnelToggle admin note", () => {
  it("shown_when_off_hidden_when_on", () => {
    expect(mountToggle(tunnel()).wrapper.find("#tunnel-note").exists()).toBe(true);
    mounted.wrapper.unmount();
    expect(mountToggle(tunnel({ enabled: true, status: "on" })).wrapper.find("#tunnel-note").exists()).toBe(false);
  });
});
