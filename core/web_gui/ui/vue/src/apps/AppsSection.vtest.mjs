/* The Apps tab: add and remove an app, "All apps", and an empty "Only the apps I choose" list that is never written. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import AppsSection from "./AppsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let mounted;
afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
});

function mountWith(apps, enabled = false, network = true) {
  const config = baseConfig({ tunnel: { enabled, available: true, reason: "", ...(apps ? { apps, apps_mode: "selected" } : {}) } });
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: body.rev + 1 }));
  return (mounted = mountSection(AppsSection, { state: baseState({ ...(network ? {} : { network: null }), tunnel: { enabled, status: enabled ? "on" : "off", iface: null, error: null } }), config }));
}
// A control is off when it is disabled itself or sits in a disabled fieldset (the DOM here does not apply the second rule to `:disabled`).
const off = (el) => el.disabled || el.closest("fieldset:disabled") !== null;
const rows = (w) => w.findAll(".app-name").map((r) => r.text());

describe("AppsSection", () => {
  it("adds_and_removes_an_app", async () => {
    const { wrapper } = mountWith(["a.exe"], true);
    await wrapper.get("#app-name").setValue("b.exe");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(api.mock.calls.at(-1)[2].config.tunnel.apps).toEqual(["a.exe", "b.exe"]);
    await wrapper.findAll(".app-remove")[0].trigger("click");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["b.exe"]);
    expect(api.mock.calls.at(-1)[2].config.tunnel.apps).toEqual(["b.exe"]);
  });

  it("all_apps_writes_the_mode", async () => {
    const { wrapper } = mountWith(["a.exe"], true);
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    const tunnel = api.mock.calls.at(-1)[2].config.tunnel;
    expect(tunnel.apps_mode).toBe("all");
    expect(tunnel.apps).toEqual(["a.exe"]); // the PUT carries the whole block; the stored list is untouched
  });

  it("lead_names_the_vpn", () => {
    expect(mountWith(["a.exe"]).wrapper.get("#apps-lead").text()).toBe("Apps that use your exit while the virtual network is on. Without an exit, they connect directly.");
  });

  it("power_block_button_turns_the_vpn_on_and_there_is_no_link", async () => {
    const { wrapper } = mountWith(["a.exe"]);
    expect(wrapper.find('a[href="#home"]').exists()).toBe(false);
    await wrapper.get("#tunnel-turn-on").trigger("click");
    await flushPromises();
    expect(api.mock.calls.at(-1)[2].config.tunnel.enabled).toBe(true);
  });

  it("only_mode_with_empty_list_cannot_save", async () => {
    const { wrapper } = mountWith(undefined, true);
    await wrapper.get("#apps-only").setValue(true);
    await flushPromises();
    expect(api.mock.calls.filter((c) => c[0] !== "GET")).toEqual([]);
    expect(wrapper.get("#app-need-one").text()).toBe("Add an app, or choose All apps");
  });

  it("radios_stay_available_while_vpn_is_off", () => {
    const { wrapper } = mountWith(["a.exe"], false);
    for (const id of ["#apps-only", "#apps-all", "#app-name", "#app-add"]) expect(off(wrapper.get(id).element)).toBe(false);
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(true);
  });

  it("enabled_while_vpn_is_on", () => {
    const { wrapper } = mountWith(["a.exe"], true);
    for (const id of ["#apps-only", "#apps-all", "#app-name", "#app-add"]) expect(off(wrapper.get(id).element)).toBe(false);
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
  });

  it("live_note_only_while_the_vpn_is_on", () => {
    expect(mountWith(["a.exe"], true).wrapper.get("#apps-live-note").text()).toBe("The change applies the next time the virtual network turns on.");
  });

  it("without_a_town_the_button_is_locked_and_the_reason_is_shown", () => {
    const { wrapper } = mountWith(["a.exe"], false, false);
    expect(wrapper.get("#tunnel-turn-on").element.disabled).toBe(true);
    expect(wrapper.get("#vpn-power-blocked").text()).toBe("Join a town first. The virtual network sends apps through the members of your town.");
  });
});
