/* The app list of the VPN: typing, browsing, removing, "All apps", and the turn-on button that waits for an app. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../../core/api.ts";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import AppList from "./AppList.vue";
import TunnelPanel from "./TunnelPanel.vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let mounted;
afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
});

const tunnel = { enabled: false, status: "off", iface: null, error: null };
function mountWith(Component, apps) {
  const config = baseConfig({ tunnel: { enabled: false, available: true, reason: "", ...(apps ? { apps } : {}) } });
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: body.rev + 1 }));
  return (mounted = mountSection(Component, { state: baseState({ tunnel }), config }));
}
const rows = (w) => w.findAll(".app-name").map((r) => r.text());
const lastPut = () => api.mock.calls.at(-1);

describe("AppList", () => {
  it("adds_a_typed_name", async () => {
    const { wrapper } = mountWith(AppList);
    await wrapper.get("#app-name").setValue("  chatapp.exe ");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["chatapp.exe"]);
    expect(lastPut()[0]).toBe("PUT");
    expect(lastPut()[2].config.tunnel.apps).toEqual(["chatapp.exe"]);
    expect(wrapper.get("#app-name").element.value).toBe("");
  });

  it("browse_takes_the_file_name", async () => {
    const { wrapper } = mountWith(AppList);
    const input = wrapper.get("#app-file");
    expect(input.attributes("accept")).toBe(".exe");
    const file = new File(["x"], "game.exe");
    Object.defineProperty(input.element, "files", { value: [file], configurable: true });
    await input.trigger("change");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["game.exe"]);
    expect(lastPut()[2].config.tunnel.apps).toEqual(["game.exe"]);
  });

  it("removes_a_row", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe", "b.exe"]);
    await wrapper.findAll(".app-remove")[0].trigger("click");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["b.exe"]);
    expect(lastPut()[2].config.tunnel.apps).toEqual(["b.exe"]);
  });

  it("all_apps_saves_an_empty_list", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe"]);
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    expect(lastPut()[2].config.tunnel.apps).toEqual([]);
    expect(wrapper.find("#app-editor").exists()).toBe(false);
  });

  it("turn_on_is_disabled_without_apps", async () => {
    const { wrapper } = mountWith(TunnelPanel);
    await flushPromises();
    const button = wrapper.get("#tunnel-turn-on");
    expect(button.element.disabled).toBe(true);
    expect(wrapper.get("#app-need-one").text()).toBe("Add an app, or choose All apps");
    await wrapper.get("#app-name").setValue("a.exe");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(wrapper.get("#tunnel-turn-on").element.disabled).toBe(false);
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    expect(wrapper.get("#tunnel-turn-on").element.disabled).toBe(false);
  });
});
