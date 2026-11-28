/* "Overview" with the VPN on: the state panel names the apps the VPN carries. */

import { afterEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createStore, STORE_KEY } from "../core/store.ts";
import { applySnapshot } from "../testing/snapshot.mjs";
import { baseConfig, baseState, PEER_FULL } from "../testing/section.mjs";
import { WINDOWS_EDGE } from "../testing/wizard.mjs";
import HomeSection from "./HomeSection.vue";

let wrapper;

afterEach(() => {
  wrapper?.unmount();
  Reflect.deleteProperty(navigator, "userAgent");
});

function show(mode, status = "on") {
  localStorage.clear();
  localStorage.setItem("meshtown.homeSetup", "done");
  Object.defineProperty(navigator, "userAgent", { value: WINDOWS_EDGE, configurable: true });
  const exit = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", active: true };
  const state = baseState({
    route: { state: "exit", exits: [exit] },
    tunnel: { enabled: true, status, iface: "mesh0", error: null },
    socks: { enabled: true, listen: "127.0.0.1:1080" },
  });
  const store = createStore();
  applySnapshot(store, { state, config: baseConfig({ tunnel: { available: true, apps_mode: mode, apps: [] } }), configRev: 1 });
  wrapper = mount(HomeSection, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  return wrapper;
}

describe("Overview panel with the VPN on", () => {
  it("all apps", () => expect(show("all").get("#route-state").text()).toBe("All apps connect through peer-one"));
  it("selected apps", () => expect(show("selected").get("#route-state").text()).toBe("The chosen apps connect through peer-one"));
  it("the VPN is off: the browser wording", () => expect(show("all", "off").get("#route-state").text()).toBe("In the browser, sites open through peer-one"));
});
