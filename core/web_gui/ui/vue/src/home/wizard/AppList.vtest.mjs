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
// `mode` "selected" with no list opens an empty "Only the apps I choose"; no mode and no list is a node with no choice made.
function mountWith(Component, apps, mode) {
  const config = baseConfig({ tunnel: { enabled: false, available: true, reason: "", ...(apps ? { apps } : {}), ...(mode ? { apps_mode: mode } : {}) } });
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: body.rev + 1 }));
  return (mounted = mountSection(Component, { state: baseState({ tunnel }), config }));
}
const rows = (w) => w.findAll(".app-name").map((r) => r.text());
const lastPut = () => api.mock.calls.at(-1);

describe("AppList", () => {
  it("adds_a_typed_name", async () => {
    const { wrapper } = mountWith(AppList, undefined, "selected");
    await wrapper.get("#app-name").setValue("  chatapp.exe ");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["chatapp.exe"]);
    expect(lastPut()[0]).toBe("PUT");
    expect(lastPut()[2].config.tunnel.apps).toEqual(["chatapp.exe"]);
    expect(lastPut()[2].config.tunnel.apps_mode).toBe("selected");
    expect(wrapper.get("#app-name").element.value).toBe("");
  });

  it("browse_takes_the_file_name", async () => {
    const { wrapper } = mountWith(AppList, undefined, "selected");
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

  it("all_apps_writes_the_mode_and_keeps_the_list", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe"]);
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    const tunnel = lastPut()[2].config.tunnel;
    expect(tunnel.apps_mode).toBe("all");
    expect(tunnel.apps).toEqual(["a.exe"]); // the PUT carries the whole block; the stored list is untouched
    expect(wrapper.find("#app-editor").exists()).toBe(false);
  });

  it("only_after_all_restores_the_stored_list", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe", "b.exe"], "selected");
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    await wrapper.get("#apps-only").setValue(true);
    await flushPromises();
    expect(rows(wrapper)).toEqual(["a.exe", "b.exe"]);
    expect(lastPut()[2].config.tunnel).toMatchObject({ apps: ["a.exe", "b.exe"], apps_mode: "selected" });
  });

  it("stored_list_with_mode_all_opens_in_all", () => {
    const { wrapper } = mountWith(AppList, ["a.exe"], "all");
    expect(wrapper.get("#apps-all").element.checked).toBe(true);
    expect(wrapper.find("#app-editor").exists()).toBe(false);
  });

  it("missing_mode_with_list_reads_only", () => {
    const { wrapper } = mountWith(AppList, ["a.exe"]);
    expect(wrapper.get("#apps-only").element.checked).toBe(true);
    expect(rows(wrapper)).toEqual(["a.exe"]);
  });

  it("no_config_opens_in_all", () => {
    const { wrapper } = mountWith(AppList);
    expect(wrapper.get("#apps-all").element.checked).toBe(true);
  });

  it("row_text_has_a_space_before_remove", () => {
    const { wrapper } = mountWith(AppList, ["curl.exe"]);
    expect(wrapper.get(".app-row").text()).toBe("curl.exe Remove");
  });

  it("turn_on_is_disabled_without_apps", async () => {
    const { wrapper } = mountWith(TunnelPanel, undefined, "selected");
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
