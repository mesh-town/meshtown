/* The auto-configuration address for a phone through the computer, and the own-browser address (no wildcard host). */

import { describe, expect, it } from "vitest";
import { laptopState } from "../../testing/nets-states.mjs";
import { sharedPacUrl } from "../../lan/nets-view.ts";
import { proxyView } from "./browser-setup.ts";
import { guideFor } from "../wizard/guide-content.ts";

const shared = (pac, access = "localnet") => {
  const state = laptopState({ access });
  state.socks = { ...state.socks, enabled: true, listen: access === "localnet" ? "0.0.0.0:1080" : "127.0.0.1:1080", pac_url: pac, lan: [{ addr: "192.168.1.5:1080", iface: "en0" }] };
  return state;
};

describe("pac address for the phone and the own browser", () => {
  it("ios shared guide shows lan pac", () => {
    const state = shared("http://0.0.0.0:1080/proxy.pac");
    expect(sharedPacUrl(state)).toBe("http://192.168.1.5:1080/proxy.pac");
    expect(guideFor("system", "ios", "chrome", "shared").lanPac).toBe(true);
  });
  it("own browser pac never wildcard", () => {
    expect(proxyView(shared("http://0.0.0.0:1080/proxy.pac")).pacUrl).toBe("http://127.0.0.1:1080/proxy.pac");
  });
  it("localhost pac unchanged", () => {
    const state = shared("http://127.0.0.1:1080/proxy.pac", "localhost");
    expect(proxyView(state).pacUrl).toBe("http://127.0.0.1:1080/proxy.pac");
    expect(sharedPacUrl(state)).toBeNull();
  });
});
