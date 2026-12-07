/* The app list of the VPN: typing, browsing, removing, "All apps", and the turn-on button that waits for an app. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../../core/api.ts";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import AppList from "./AppList.vue";
import TunnelPanel from "./TunnelPanel.vue";
import AppsSection from "../../apps/AppsSection.vue";
import { h } from "vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const WIN_UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const LINUX_UA = "Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0";
const MAC_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const setUa = (value) => Object.defineProperty(navigator, "userAgent", { value, configurable: true });

let mounted;
afterEach(() => {
  Reflect.deleteProperty(navigator, "userAgent");
  mounted.wrapper.unmount();
  api.mockReset();
});

const tunnel = { enabled: false, status: "off", iface: null, error: null };
// `mode` "selected" with no list opens an empty "Only the apps I choose"; no mode and no list is a node with no choice made.
function mountWith(Component, apps, mode, props) {
  const config = baseConfig({ tunnel: { enabled: false, available: true, reason: "", ...(apps ? { apps } : {}), ...(mode ? { apps_mode: mode } : {}) } });
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: body.rev + 1 }));
  return (mounted = mountSection(Component, { state: baseState({ tunnel }), config, props }));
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
    setUa(WIN_UA);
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

  it("picker_only_on_windows", () => {
    setUa(MAC_UA);
    const mac = mountWith(AppList, undefined, "selected");
    expect(mac.wrapper.find("#app-file").exists()).toBe(false);
    expect(mac.wrapper.find("#app-browse").exists()).toBe(false);
    mac.wrapper.unmount();
    setUa(WIN_UA);
    expect(mountWith(AppList, undefined, "selected").wrapper.find("#app-browse").exists()).toBe(true);
  });

  it("placeholder_per_os", () => {
    setUa(WIN_UA);
    const win = mountWith(AppList, undefined, "selected");
    expect(win.wrapper.get("#app-name").attributes("placeholder")).toBe("chatapp.exe");
    win.wrapper.unmount();
    setUa(MAC_UA);
    expect(mountWith(AppList, undefined, "selected").wrapper.get("#app-name").attributes("placeholder")).toBe("Chat App.app");
    setUa(LINUX_UA);
    expect(mountWith(AppList, undefined, "selected").wrapper.get("#app-name").attributes("placeholder")).toBe("firefox");
  });

  it("removes_a_row", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe", "b.exe"], "selected");
    await wrapper.findAll(".app-remove")[0].trigger("click");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["b.exe"]);
    expect(lastPut()[2].config.tunnel.apps).toEqual(["b.exe"]);
  });

  it("all_apps_writes_the_mode_and_keeps_the_list", async () => {
    const { wrapper } = mountWith(AppList, ["a.exe"], "selected");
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

  it("missing_mode_reads_all", () => {
    const { wrapper } = mountWith(AppList, ["a.exe"]);
    expect(wrapper.get("#apps-all").element.checked).toBe(true);
    expect(wrapper.find("#app-editor").exists()).toBe(false);
  });

  it("no_config_opens_in_all", () => {
    const { wrapper } = mountWith(AppList);
    expect(wrapper.get("#apps-all").element.checked).toBe(true);
  });

  it("row_text_has_a_space_before_remove", () => {
    const { wrapper } = mountWith(AppList, ["curl.exe", "b.exe"], "selected");
    expect(wrapper.get(".app-row").text()).toBe("curl.exe Remove");
  });

  it("hideQuestion_drops_the_h4_and_labels_the_group_by_the_given_id", () => {
    const { wrapper } = mountWith(AppList, undefined, "selected", { hideQuestion: true, labelledby: "wizard-q-mode", idPrefix: "wz-" });
    expect(wrapper.find("h4").exists()).toBe(false);
    expect(wrapper.find("#wz-app-list-q").exists()).toBe(false);
    expect(wrapper.get('[role="radiogroup"]').attributes("aria-labelledby")).toBe("wizard-q-mode");
  });
});

describe("AppList last app and id prefix", () => {
  it("every row has a Remove button", () => {
    for (const apps of [["curl.exe"], ["a.exe", "b.exe", "c.exe"]]) {
      const { wrapper } = mountWith(AppList, apps, "selected");
      expect(wrapper.findAll(".app-remove")).toHaveLength(apps.length);
      expect(wrapper.text()).not.toContain("To remove it");
      wrapper.unmount();
    }
  });
  it("removes the last app and saves an empty list", async () => {
    const { wrapper } = mountWith(AppList, ["curl.exe"], "selected");
    await wrapper.get(".app-remove").trigger("click");
    await flushPromises();
    expect(rows(wrapper)).toEqual([]);
    expect(lastPut()[2].config.tunnel.apps).toEqual([]);
    expect(lastPut()[2].config.tunnel.apps_mode).toBe("selected");
    expect(wrapper.get("#app-need-one").text()).toBe("Add at least one app.");
  });
  it("all_mode_shows_no_rows", () => {
    const { wrapper } = mountWith(AppList, ["curl.exe"], "all");
    expect(wrapper.find("#app-editor").exists()).toBe(false);
  });
  it("id_prefix_renames_ids_and_labels", () => {
    mounted = mountSection(AppList, { state: baseState({ tunnel }), config: baseConfig({ tunnel: { available: true, apps_mode: "selected" } }), props: { idPrefix: "wz-" } });
    const w = mounted.wrapper;
    for (const id of ["wz-app-list", "wz-app-list-q", "wz-apps-only", "wz-apps-all"]) expect(w.find("#" + id).exists()).toBe(true);
    expect(w.find("#app-list").exists()).toBe(false);
    expect(w.get("[role=radiogroup]").attributes("aria-labelledby")).toBe("wz-app-list-q");
  });
});

describe("AppList ids across the wizard and the Apps tab", () => {
  it("every_id_appears_once_when_both_are_mounted", () => {
    const config = baseConfig({ tunnel: { enabled: false, available: true, reason: "", apps_mode: "selected", apps: ["a.exe"] } });
    const Both = { render: () => h("div", [h(TunnelPanel), h(AppsSection)]) };
    mounted = mountSection(Both, { state: baseState({ tunnel }), config });
    const ids = [...mounted.wrapper.element.querySelectorAll("[id]")].map((e) => e.id);
    for (const id of ["app-list", "apps-only", "apps-all", "app-list-q", "wz-app-list", "wz-apps-only", "wz-apps-all"]) expect(ids.filter((x) => x === id)).toHaveLength(1);
  });
});
