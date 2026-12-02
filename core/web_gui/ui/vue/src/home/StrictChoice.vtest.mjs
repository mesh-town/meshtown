/* The strict-mode question (a row of the setup wizard): marked by the node state, a click writes
 * `socks.strict`, a refusal shows an error and returns the tile to the state. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { ApiError, api } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import StrictChoice from "./StrictChoice.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const proxy = (strict) => ({ socks: { enabled: true, listen: "127.0.0.1:1080", pac_url: "http://127.0.0.1:1080/proxy.pac", ...(strict === undefined ? {} : { strict }) } });
let mounted;

afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
});

function mountChoice(strict, state = baseState(proxy(strict))) {
  return (mounted = mountSection(StrictChoice, { state, config: baseConfig({ socks: { enabled: true, port: 1080 } }) }));
}

const pressed = (wrapper) => [wrapper.get("#strict-off").attributes("aria-pressed"), wrapper.get("#strict-on").attributes("aria-pressed")];

describe("StrictChoice", () => {
  it("the lead, two tiles and the hint of the pressed one", async () => {
    api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
    const { wrapper } = mountChoice(false);
    expect(wrapper.get("#strict-lead").text()).toBe("While Mesh Town runs, sites see the location of your exit. Choose what the browser does when it can't reach Mesh Town or your exit. This happens, for example, when you quit Mesh Town or the exit goes offline.");
    expect(wrapper.get("#strict-off").text()).toBe("Open sites directly");
    expect(wrapper.get("#strict-on").text()).toBe("Never open sites directly");
    expect(wrapper.get("#strict-hint").text()).toBe("Sites keep working, but they see where you really are.");
    await wrapper.get("#strict-on").trigger("click");
    await flushPromises();
    expect(wrapper.get("#strict-hint").text()).toBe("Sites don't open until Mesh Town and your exit are back. Choose this if a bank or another service locks your account when you sign in from another country.");
  });

  it.each([[false, ["true", "false"]], [true, ["false", "true"]], [undefined, ["true", "false"]]])("state strict=%s: tiles pressed %j", (strict, expected) => {
    expect(pressed(mountChoice(strict).wrapper)).toEqual(expected);
  });

  it("the root is a plain block with no fieldset and no details", () => {
    const { wrapper } = mountChoice(false);
    expect(wrapper.find("fieldset").exists()).toBe(false);
    expect(wrapper.find("details").exists()).toBe(false);
  });

  it("a click on the second answer sends {socks.strict: true}", async () => {
    api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
    const { wrapper } = mountChoice(false);
    await wrapper.get("#strict-on").trigger("click");
    await flushPromises();
    const [method, path, body] = api.mock.calls.find((c) => c[0] === "PUT");
    expect([method, path]).toEqual(["PUT", "/api/config"]);
    expect(body.config.socks.strict).toBe(true);
    expect(wrapper.find("#strict-error").exists()).toBe(false);
    expect(pressed(wrapper)).toEqual(["false", "true"]);
  });

  it("a refusal: the error line, the tile goes back to the state", async () => {
    api.mockRejectedValue(new ApiError(500, "write_failed", "disk full"));
    const { wrapper } = mountChoice(false);
    await wrapper.get("#strict-on").trigger("click");
    await flushPromises();
    expect(wrapper.get("#strict-error").text()).not.toBe("");
    expect(pressed(wrapper)).toEqual(["true", "false"]);
  });

  it("a refusal, then a successful retry: the error goes away, the tile is on the new value", async () => {
    api.mockRejectedValueOnce(new ApiError(500, "write_failed", "disk full"));
    api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
    const { wrapper } = mountChoice(false);
    await wrapper.get("#strict-on").trigger("click");
    await flushPromises();
    expect(wrapper.find("#strict-error").exists()).toBe(true);
    await wrapper.get("#strict-on").trigger("click");
    await flushPromises();
    expect(wrapper.find("#strict-error").exists()).toBe(false);
    expect(pressed(wrapper)).toEqual(["false", "true"]);
  });

  describe("in the VPN branch", () => {
    const ON_CHOSEN = "While Mesh Town is stopped, the chosen apps can't go online. Local addresses still work.";
    const ON_ALL = "While Mesh Town is stopped, no app but Mesh Town can go online. Local addresses still work.";
    const OFF_CHOSEN = "While Mesh Town is stopped, the chosen apps connect directly, from your real location.";
    const OFF_ALL = "While Mesh Town is stopped, apps connect directly, from your real location.";
    const LATER = "The change takes effect the next time the virtual network turns on.";
    const mountVpn = (strict, mode, tunnel = {}) => (mounted = mountSection(StrictChoice, {
      props: { vpn: true },
      state: baseState({ socks: { enabled: true, listen: "127.0.0.1:1080", strict }, tunnel: { enabled: false, status: "off", iface: null, error: null, ...tunnel } }),
      config: baseConfig({ socks: { enabled: true, port: 1080 }, tunnel: { available: true, apps_mode: mode, apps: mode === "selected" ? ["a.exe"] : [] } }),
    }));

    it.each([
      [true, "selected", ON_CHOSEN],
      [true, "all", ON_ALL],
      [false, "selected", OFF_CHOSEN],
      [false, "all", OFF_ALL],
    ])("strict=%s mode=%s: the hint is verbatim", (strict, mode, text) => {
      const { wrapper } = mountVpn(strict, mode);
      expect(wrapper.get("#strict-hint").text()).toBe(text);
      expect(wrapper.get("#strict-lead").text()).toBe("Choose what the apps do while Mesh Town is stopped.");
      expect(wrapper.get("#strict-hint").text()).not.toContain("browser");
    });

    it("the 'next time' phrase shows only after the answer is changed while the VPN is on or starting", async () => {
      const { wrapper } = mountVpn(true, "all", { enabled: true, status: "on" });
      expect(wrapper.get("#strict-hint").text()).toBe(ON_ALL);
      api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
      await wrapper.get("#strict-off").trigger("click");
      await flushPromises();
      expect(wrapper.get("#strict-hint").text()).toBe(OFF_ALL + " " + LATER);
      mounted.wrapper.unmount();
      const idle = mountVpn(true, "all");
      await idle.wrapper.get("#strict-off").trigger("click");
      await flushPromises();
      expect(idle.wrapper.get("#strict-hint").text()).not.toContain("takes effect the next time");
    });

    it("the tiles name apps, not sites", () => {
      const { wrapper } = mountVpn(false, "all");
      expect(wrapper.get("#strict-off").text()).toBe("Let apps connect directly");
      expect(wrapper.get("#strict-on").text()).toBe("Keep apps offline");
    });

    it("the switch writes socks.strict", async () => {
      api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
      const { wrapper } = mountVpn(false, "all");
      await wrapper.get("#strict-on").trigger("click");
      await flushPromises();
      const [, , body] = api.mock.calls.find((c) => c[0] === "PUT");
      expect(body.config.socks.strict).toBe(true);
    });
  });
});
