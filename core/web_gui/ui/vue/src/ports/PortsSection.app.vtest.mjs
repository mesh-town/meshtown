/* "Ports shared with you" in the phone app: a read-only list. Outside the app the own-ports card and "Open" stay. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const APP_AGENT = "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android";
const URL_80 = "http://finch.meshtown";
const ROW = { node: "ab", node_name: "finch", online: true, port: 80, name: "luci", published: true, opened: null, web_url: URL_80 };

let mounted;

function show(app) {
  if (app) Object.defineProperty(navigator, "userAgent", { value: APP_AGENT, configurable: true });
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: baseState({ ports: { published: [], network: [ROW] } }),
    config: baseConfig({ ports: { published: [], opened: [] } }),
  });
  return mounted.wrapper;
}

afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("in the phone app", () => {
  it("lists the shared port with its link and the Copy button", () => {
    const w = show(true);
    expect(w.get("#ports-net-tbody a").attributes("href")).toBe(URL_80);
    expect(w.get(`#ports-net-tbody button[aria-label="Copy address ${URL_80}"]`).text()).toBe("Copy");
  });

  it("has no own-ports table, no publish form, no Open or Close buttons", () => {
    const w = show(true);
    expect(w.find("#ports-own-tbody").exists()).toBe(false);
    expect(w.text()).not.toContain("Ports you share");
    expect(w.find("#port-add-error").exists()).toBe(false);
    expect(w.find("[data-port-open]").exists()).toBe(false);
    expect(w.find("[data-port-close]").exists()).toBe(false);
    expect(w.findAll("table[aria-label='Ports shared with you'] thead th")).toHaveLength(3);
  });

  it("the hints name the browser of the phone and no button that the app does not have", () => {
    const hints = show(true).findAll("#ports-net-details p.hint").map((p) => p.text());
    expect(hints).toHaveLength(3);
    expect(hints[0]).toContain("Tap an address to open it in the browser of this phone.");
    expect(hints.join(" ")).not.toContain("Open on this computer");
  });
});

describe("outside the app", () => {
  it("keeps the own-ports card and the Open button", () => {
    const w = show(false);
    expect(w.find("#ports-own-tbody").exists()).toBe(true);
    expect(w.find("[data-port-open]").exists()).toBe(true);
  });
});
