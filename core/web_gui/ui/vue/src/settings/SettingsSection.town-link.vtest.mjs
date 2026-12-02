/* The card of the town in Settings points to "Town settings" (Towns → This computer). The name, "Leave town"
 * and "Delete town" live only there. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import { api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import { membersReply, withMembersSummary } from "../testing/members-fixtures.mjs";
import SettingsSection from "./SettingsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const META = { read_only: [], restart_fields: [], restart_pending: [], cli_overrides: [] };
const NET = { id_hex: "net-aaaa", label: "demo-network", masked: "demo-network--••••" };
const LINK = "#settings-net-card #settings-town-link a";
let mounted;

afterEach(() => mounted.wrapper.unmount());

describe("Settings: the town card", () => {
  it("link: \"Town settings →\" goes to the This computer tab; no leave, delete or name controls", () => {
    const { wrapper } = mountSettings();
    expect(wrapper.get(LINK).text()).toBe("Town settings →");
    expect(wrapper.get(LINK).attributes("href")).toBe("#peers/main/device");
    expect(wrapper.find("#settings-leave-btn").exists()).toBe(false);
    expect(wrapper.find("#settings-delete-net-btn").exists()).toBe(false);
    expect(wrapper.find("#settings-node-name").exists()).toBe(false);
    expect(wrapper.find("#settings-node-name-row").exists()).toBe(false);
  });

  it("link: the link comes after the Stop button", () => {
    const { wrapper } = mountSettings();
    const order = [...wrapper.element.querySelectorAll("#settings-town-link, #stop-node-btn")].map((el) => el.id);
    expect(order).toEqual(["stop-node-btn", "settings-town-link"]);
  });

  it("link: no town — no link", () => {
    const { wrapper } = mountSettings({ network: null, peers: [] });
    expect(wrapper.find("#settings-town-link").exists()).toBe(false);
  });

  it("link: the node is excluded (the state says so) — no link", () => {
    const { wrapper } = mountSettings(withMembersSummary(baseState({ network: NET }), { me_excluded: true }));
    expect(wrapper.find("#settings-town-link").exists()).toBe(false);
  });

  it("link: the node is excluded (only the member list says so) — no link", async () => {
    const { wrapper, store } = mountSettings();
    store.members = membersReply({ me_excluded: true });
    await nextTick();
    expect(wrapper.find("#settings-town-link").exists()).toBe(false);
  });
});

function mountSettings(over = {}) {
  api.mockResolvedValue({});
  const state = baseState({ network: NET, ...over });
  const config = baseConfig({ socks: { enabled: true, port: 1080 } });
  return (mounted = mountSection(SettingsSection, { state, config, configMeta: META, configFile: { writable: true } }));
}
