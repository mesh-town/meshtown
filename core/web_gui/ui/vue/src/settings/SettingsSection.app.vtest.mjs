/* `SettingsSection.vue` inside the Android app (the user agent carries `MeshTownApp/`): under "Stop Mesh Town" the note tells
 * to open the app, not to use the tray icon; the Leave hint says "phone". On a desktop both keep their old words. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { stoppedNote } from "../common/pac-texts.ts";
import { api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import SettingsSection from "./SettingsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const APP_UA = "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android";
const IOS_UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) MeshTownApp/iOS";
const HIDDEN_TITLES = ["Start at login", "Devices that can use the browser proxy", "Check sites automatically", "How often to check sites"];
const DESKTOP_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/126.0.0.0 Safari/537.36";
const META = { read_only: [], restart_fields: [], restart_pending: [], cli_overrides: [] };
const NOTE_APP = "While Mesh Town is stopped, sites in the browser open directly, without an exit. After Mesh Town starts, everything works again in about 15 seconds. To start it again, open the Mesh Town app.";
let mounted;

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  mounted.wrapper.unmount();
  vi.useRealTimers();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("Settings in the app", () => {
  it("the note under the stop button is stoppedNote(f, true): open the Mesh Town app", () => {
    const { wrapper } = setup(APP_UA);
    const note = wrapper.get("#stop-node-btn").element.nextElementSibling.textContent.trim();
    expect(note).toBe(NOTE_APP);
    expect(note).toBe(stoppedNote({ strict: false, vpn: false }, true));
  });

  it("strict and the VPN on: the app note follows the facts", () => {
    const { wrapper } = setup(APP_UA, { strict: true, tunnel: { enabled: true, status: "starting", iface: null, error: null } });
    const note = wrapper.get("#stop-node-btn").element.nextElementSibling.textContent.trim();
    expect(note).toBe(stoppedNote({ strict: true, vpn: true }, true));
  });

  it("the note does not mention the icon or the clock", () => {
    const { wrapper } = setup(APP_UA);
    const note = wrapper.get("#stop-node-btn").element.nextElementSibling.textContent;
    expect(note).not.toMatch(/icon|clock/);
  });
});

describe("Settings in the Android app: desktop settings are hidden", () => {
  it("four fields and the Phones card are gone, the stop button stays", () => {
    const { wrapper } = setup(APP_UA);
    const text = wrapper.text();
    for (const t of HIDDEN_TITLES) expect(text, t).not.toContain(t);
    expect(wrapper.find(".phones-card, #phones-card").exists()).toBe(false);
    expect(text).not.toContain("Phones");
    expect(wrapper.find("#stop-node-btn").exists()).toBe(true);
  });
});

describe("Settings in the iOS app", () => {
  it("the four fields, the Phones card and the stop button are gone", () => {
    const { wrapper } = setup(IOS_UA);
    const text = wrapper.text();
    for (const t of HIDDEN_TITLES) expect(text, t).not.toContain(t);
    expect(text).not.toContain("Phones");
    expect(wrapper.find("#stop-node-btn").exists()).toBe(false);
  });
});

describe("Settings on a desktop", () => {
  it("shows the four fields, the Phones card and the stop button", () => {
    const { wrapper } = setup(DESKTOP_UA);
    const text = wrapper.text();
    for (const t of HIDDEN_TITLES) expect(text, t).toContain(t);
    expect(text).toContain("Phones");
    expect(wrapper.find("#stop-node-btn").exists()).toBe(true);
  });

  it("the note under the stop button is stoppedNote(f, false), with the icon near the clock", () => {
    const { wrapper } = setup(DESKTOP_UA);
    const note = wrapper.get("#stop-node-btn").element.nextElementSibling.textContent.trim();
    expect(note).toBe(stoppedNote({ strict: false, vpn: false }, false));
    expect(note).toContain("icon near the clock");
  });
});

function setup(userAgent, extra = {}) {
  Object.defineProperty(navigator, "userAgent", { value: userAgent, configurable: true });
  api.mockResolvedValue({});
  const config = baseConfig({ socks: { enabled: true, port: 1080 } });
  const network = { id_hex: "net-aaaa", label: "demo-network", masked: "demo-network--••••" };
  return (mounted = mountSection(SettingsSection, { config, configMeta: META, configFile: { writable: true }, state: baseState({ network, ...(extra.strict ? { socks: { ...baseState().socks, strict: true } } : {}), ...(extra.tunnel ? { tunnel: extra.tunnel } : {}) }) }));
}
