/* The strip about access from the local network (`#access-banner`): shown on a page opened on this computer,
 * while the local network can reach it and the owner has not chosen. Two buttons save `web.access`. */

import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createStore, STORE_KEY } from "../core/store.ts";
import { saveConfigFields } from "../core/save-config.ts";
import { baseState } from "../testing/section.mjs";
import AccessBanner from "./AccessBanner.vue";

vi.mock("../core/save-config.ts", () => ({ saveConfigFields: vi.fn() }));

const NET = { name: "en0", addrs: ["192.168.1.23"], default_route: true, present: true, open: true, by: "auto" };
let wrapper;

function open({ web = {}, node = {} } = {}) {
  const base = baseState();
  const store = createStore();
  store.state = {
    ...base,
    node: { ...base.node, via_iface: null, networks: [NET], ...node },
    web: { access: "localnet", listening: "localnet", ifaces: null, access_chosen: false, ...web },
  };
  wrapper = mount(AccessBanner, { global: { provide: { [STORE_KEY]: store } } });
  return wrapper;
}
const shown = () => wrapper.find("#access-banner").exists();
const click = async (id) => { await wrapper.get(id).trigger("click"); await vi.waitFor(() => expect(saveConfigFields).toHaveBeenCalled()); await wrapper.vm.$nextTick(); };

beforeEach(() => saveConfigFields.mockReset().mockResolvedValue({ ok: true }));
afterEach(() => wrapper.unmount());

describe("the access strip", () => {
  it("shows when not chosen on this computer", () => {
    open();
    expect(wrapper.get("#access-banner").attributes("role")).toBe("alert");
    expect(wrapper.text()).toContain("Devices in your local network can open the sign-in window of this page.");
    expect(wrapper.text()).toContain("The page does not encrypt the connection. On a network that you do not trust, other people can read your password.");
    expect(wrapper.get("#access-only-here").text()).toBe("Allow this computer only");
    expect(wrapper.get("#access-keep-lan").text()).toBe("Keep the local network");
  });

  it("hidden from a network address", () => {
    open({ node: { via_iface: "eth0" } });
    expect(shown()).toBe(false);
  });

  it("hidden when chosen", () => {
    open({ web: { access_chosen: true } });
    expect(shown()).toBe(false);
  });

  it("hidden without open networks", () => {
    open({ node: { networks: [{ ...NET, open: false }] } });
    expect(shown()).toBe(false);
  });

  it("hidden in localhost mode", () => {
    open({ web: { access: "localhost" } });
    expect(shown()).toBe(false);
  });

  it("only-here saves localhost and hides", async () => {
    open();
    await click("#access-only-here");
    expect(saveConfigFields.mock.calls[0][1]).toEqual({ "web.access": "localhost" });
    expect(shown()).toBe(false);
  });

  it("keep-lan saves localnet", async () => {
    open();
    await click("#access-keep-lan");
    expect(saveConfigFields.mock.calls[0][1]).toEqual({ "web.access": "localnet" });
    expect(shown()).toBe(false);
  });

  it("save error keeps banner with reason", async () => {
    saveConfigFields.mockResolvedValue({ ok: false, error: new Error("disk full") });
    open();
    await click("#access-only-here");
    expect(shown()).toBe(true);
    expect(wrapper.text()).toContain("Couldn't save the choice: disk full.");
  });
});
