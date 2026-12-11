/* The app picker of the VPN on macOS: installed apps as checkboxes, the filter, and the fallback to the name field. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../../core/api.ts";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import AppList from "./AppList.vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const MAC_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const INSTALLED = [
  { name: "Firefox.app", path: "/Applications/Firefox.app" },
  { name: "Google Chrome.app", path: "/Applications/Google Chrome.app" },
  { name: "Safari.app", path: "/Applications/Safari.app" },
];
const tunnel = { enabled: false, status: "off", iface: null, error: null };

let mounted;
afterEach(() => {
  Reflect.deleteProperty(navigator, "userAgent");
  mounted.wrapper.unmount();
  api.mockReset();
});

async function mountMac(apps, installed) {
  Object.defineProperty(navigator, "userAgent", { value: MAC_UA, configurable: true });
  const config = baseConfig({ tunnel: { enabled: false, available: true, reason: "", apps_mode: "selected", ...(apps ? { apps } : {}) } });
  api.mockImplementation(async (method, path, body) => {
    if (method === "GET" && path === "/api/apps/installed") {
      if (!installed) throw new Error("down");
      return { apps: installed };
    }
    return { config: body.config, rev: body.rev + 1 };
  });
  mounted = mountSection(AppList, { state: baseState({ tunnel }), config });
  await flushPromises();
  return mounted.wrapper;
}
const puts = () => api.mock.calls.filter((c) => c[0] === "PUT");
const ticks = (w) => w.findAll(".app-pick-row input");

describe("AppPicker", () => {
  it("checking an installed app adds it and saves", async () => {
    const w = await mountMac(undefined, INSTALLED);
    expect(ticks(w)).toHaveLength(3);
    await ticks(w)[1].setValue(true);
    await flushPromises();
    expect(puts().at(-1)[2].config.tunnel.apps).toEqual(["Google Chrome.app"]);
    expect(w.findAll(".app-name").map((r) => r.text())).toEqual(["Google Chrome.app"]);
    expect(ticks(w)[1].element.checked).toBe(true);
  });

  it("unchecking removes it", async () => {
    const w = await mountMac(["Safari.app", "Firefox.app"], INSTALLED);
    expect(ticks(w)[2].element.checked).toBe(true);
    await ticks(w)[2].setValue(false);
    await flushPromises();
    expect(puts().at(-1)[2].config.tunnel.apps).toEqual(["Firefox.app"]);
    expect(ticks(w)[2].element.checked).toBe(false);
  });

  it("filter narrows the rows", async () => {
    const w = await mountMac(undefined, INSTALLED);
    await w.get("#app-find").setValue("CHR");
    expect(w.findAll(".app-pick-name").map((r) => r.text())).toEqual(["Google Chrome.app"]);
  });

  it("empty installed list shows the name field", async () => {
    const w = await mountMac(undefined, []);
    expect(w.find("#app-find").exists()).toBe(false);
    expect(w.find("#app-name").exists()).toBe(true);
    expect(w.find("#app-by-name").exists()).toBe(false);
  });

  it("the by-name link opens the form", async () => {
    const w = await mountMac(undefined, INSTALLED);
    expect(w.find("#app-name").exists()).toBe(false);
    await w.get("#app-by-name").trigger("click");
    expect(w.find("#app-name").exists()).toBe(true);
  });

  it("the by-name form keeps the picker on the screen", async () => {
    const w = await mountMac(undefined, INSTALLED);
    await w.get("#app-by-name").trigger("click");
    expect(w.find("#app-find").exists()).toBe(true);
    expect(w.find("#app-by-name").exists()).toBe(false);
  });
});
