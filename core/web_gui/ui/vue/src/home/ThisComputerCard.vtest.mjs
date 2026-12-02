/* "This computer" on Home: the state line with a link; with `bare` the name field and the switch. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { apiTable, baseConfig, baseState, mountSection } from "../testing/section.mjs";
import ThisComputerCard from "./ThisComputerCard.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const putConfig = (body) => ({ config: body.config, rev: 2 });
let mounted;

beforeEach(() => localStorage.clear());
afterEach(() => mounted.wrapper.unmount());

describe("ThisComputerCard", () => {
  it("state line: on — the state text and a Change link to the Towns tab; no name field, no switch", () => {
    const { wrapper } = mountComputer(baseState(), { config: baseConfig({ exit: { enabled: true } }) });
    expect(wrapper.get("#home-computer-line").text()).toBe("Members can open sites through this computer. Sites see its IP address. Change");
    const link = wrapper.get("#home-computer-line a");
    expect(link.text()).toBe("Change");
    expect(link.attributes("href")).toBe("#peers/main/device");
    expect(wrapper.find("#field-node-name").exists()).toBe(false);
    expect(wrapper.find("#field-exit-enabled").exists()).toBe(false);
  });

  it("state line: off — the off text and the same link", () => {
    const { wrapper } = mountComputer(baseState(), { config: baseConfig({ exit: { enabled: false } }) });
    expect(wrapper.get("#home-computer-line").text()).toBe("Members can't open sites through this computer. Change");
    expect(wrapper.get("#home-computer-line a").attributes("href")).toBe("#peers/main/device");
  });

  it("bare: the name field is labeled \"This computer's name\" and holds the name", () => {
    const { wrapper } = mountComputer(baseState(), {}, true);
    expect(wrapper.get('label[for="field-node-name"]').text()).toBe("This computer's name");
    expect(wrapper.get("#field-node-name").element.value).toBe("finch-unwary");
  });

  it("bare: Enter in the name field — PUT with the new name, the status is \"Saved\"", async () => {
    api.mockImplementation(apiTable({ "PUT /api/config": putConfig }));
    const { wrapper } = mountComputer(baseState(), {}, true);
    await wrapper.get("#field-node-name").setValue("office");
    await wrapper.get("#field-node-name").trigger("keydown", { key: "Enter" });
    await flushPromises();
    const body = api.mock.calls[0][2];
    expect(body.config.node.name).toBe("office");
    expect(wrapper.get("#field-node-name-status").text()).toBe("Saved");
  });

  it("bare: the name is pinned by the command line — the field is unavailable", () => {
    const { wrapper } = mountComputer(baseState(), { configMeta: { read_only: ["node.name"], restart_fields: [], restart_pending: [], cli_overrides: [] } }, true);
    expect(wrapper.get("#field-node-name").attributes("disabled")).toBeDefined();
  });

  it("bare: the switch stands per the config and is labeled with the town", () => {
    const { wrapper } = mountComputer(baseState(), { config: baseConfig({ exit: { enabled: true } }) }, true);
    expect(wrapper.get("#home-exit-server").text()).toContain("Let members of \"");
    expect(wrapper.get("#home-exit-server").text()).toContain("\" open sites through this computer");
    expect(wrapper.get("#field-exit-enabled").element.checked).toBe(true);
  });

  it("bare: the node refuses on toggling — the switch goes back", async () => {
    api.mockRejectedValue(new Error("network"));
    const { wrapper } = mountComputer(baseState(), { config: baseConfig({ exit: { enabled: true } }) }, true);
    await wrapper.get("#field-exit-enabled").setValue(false);
    await flushPromises();
    expect(wrapper.get("#field-exit-enabled").element.checked).toBe(true);
  });
});

function mountComputer(state = baseState(), extra = {}, bare = false) {
  return (mounted = mountSection(ThisComputerCard, { state, ...extra, props: { bare } }));
}
