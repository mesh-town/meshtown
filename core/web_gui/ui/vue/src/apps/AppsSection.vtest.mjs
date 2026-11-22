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

function mountWith(apps, enabled = false) {
  const config = baseConfig({ tunnel: { enabled, available: true, reason: "", ...(apps ? { apps } : {}) } });
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: body.rev + 1 }));
  return (mounted = mountSection(AppsSection, { state: baseState({ tunnel: { enabled, status: enabled ? "on" : "off", iface: null, error: null } }), config }));
}
const rows = (w) => w.findAll(".app-name").map((r) => r.text());

describe("AppsSection", () => {
  it("adds_and_removes_an_app", async () => {
    const { wrapper } = mountWith(["a.exe"]);
    await wrapper.get("#app-name").setValue("b.exe");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(api.mock.calls.at(-1)[2].config.tunnel.apps).toEqual(["a.exe", "b.exe"]);
    await wrapper.findAll(".app-remove")[0].trigger("click");
    await flushPromises();
    expect(rows(wrapper)).toEqual(["b.exe"]);
    expect(api.mock.calls.at(-1)[2].config.tunnel.apps).toEqual(["b.exe"]);
  });

  it("all_apps_writes_empty_list", async () => {
    const { wrapper } = mountWith(["a.exe"]);
    await wrapper.get("#apps-all").setValue(true);
    await flushPromises();
    expect(api.mock.calls.at(-1)[2].config.tunnel.apps).toEqual([]);
  });

  it("only_mode_with_empty_list_cannot_save", async () => {
    const { wrapper } = mountWith(["a.exe"]);
    await wrapper.findAll(".app-remove")[0].trigger("click");
    await flushPromises();
    expect(api).not.toHaveBeenCalled();
    expect(wrapper.get("#app-need-one").text()).toBe("Add an app, or choose All apps");
  });

  it("live_note_only_while_the_vpn_is_on", () => {
    expect(mountWith(["a.exe"], true).wrapper.get("#apps-live-note").text()).toBe("Applies the next time VPN turns on");
  });
});
