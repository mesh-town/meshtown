// The token row of "Settings" on a computer and in the phone app.
import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { TOKEN_KEY } from "../core/token.ts";
import { baseConfig, mountSection } from "../testing/section.mjs";
import SettingsSection from "./SettingsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const META = { read_only: [], restart_fields: [], restart_pending: [], cli_overrides: [] };
const APP_UA = "Mozilla/5.0 MeshTownApp/Android";
let mounted;

afterEach(() => {
  mounted.wrapper.unmount();
  sessionStorage.clear();
});

function mountSettings() {
  return (mounted = mountSection(SettingsSection, { config: baseConfig(), configMeta: META, configFile: { writable: true } }));
}

async function replace(wrapper) {
  vi.stubGlobal("confirm", () => true);
  api.mockResolvedValue({ token: "new-tok" });
  await wrapper.get("#token-rotate-btn").trigger("click");
  await flushPromises();
}

const shown = (wrapper) => wrapper.get("#token-display").text();
const toggle = (wrapper) => wrapper.get("#token-show-btn").trigger("click");

describe("SettingsSection: the access token", () => {
  it("no Show button without a token", () => {
    const { wrapper } = mountSettings();
    expect(wrapper.find("#token-show-btn").exists()).toBe(false);
    expect(wrapper.find("#token-rotate-btn").exists()).toBe(true);
  });

  it("replace then hide then show: a computer keeps the new token in the page only", async () => {
    const { wrapper } = mountSettings();
    await replace(wrapper);
    expect(shown(wrapper)).toBe("new-tok");
    await toggle(wrapper);
    expect(shown(wrapper)).toBe("••••••••");
    await toggle(wrapper);
    expect(shown(wrapper)).toBe("new-tok");
    expect(sessionStorage.getItem(TOKEN_KEY)).toBeNull();
  });

  it("phone app: Show reads the stored token, Replace stores the new one", async () => {
    vi.spyOn(navigator, "userAgent", "get").mockReturnValue(APP_UA);
    sessionStorage.setItem(TOKEN_KEY, "old-tok");
    const { wrapper } = mountSettings();
    await toggle(wrapper);
    expect(shown(wrapper)).toBe("old-tok");
    await replace(wrapper);
    expect(sessionStorage.getItem(TOKEN_KEY)).toBe("new-tok");
  });
});
