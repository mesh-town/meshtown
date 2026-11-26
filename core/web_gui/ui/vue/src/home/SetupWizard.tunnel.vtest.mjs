/* The wizard offers the "mode" row only where the VPN can be turned on (`tunnel.available`). */

import { flushPromises } from "@vue/test-utils";
import { afterEach, describe, expect, it } from "vitest";
import { baseConfig, baseState } from "../testing/section.mjs";
import { click, mountWizard, rows, unmountWizard } from "../testing/wizard.mjs";

const TUNNEL = { enabled: false, status: "off", iface: null, error: null };
let mounted;
const mount = (available) => (mounted = mountWizard({
  mark: "browser", scope: "system", state: baseState({ tunnel: TUNNEL, socks: { enabled: true, listen: "127.0.0.1:1080" } }), config: baseConfig({ tunnel: { available } }),
}));

afterEach(() => unmountWizard(mounted));

describe("SetupWizard > mode row", () => {
  it("shown for Windows when the VPN is available", async () => {
    const { wrapper } = mount(true);
    await click(wrapper, "#os-windows");
    expect(rows(wrapper)).toContain("mode");
  });

  it("no mode row when the VPN is not available, even for Windows", async () => {
    const { wrapper } = mount(false);
    await click(wrapper, "#os-windows");
    expect(rows(wrapper)).not.toContain("mode");
  });
});

describe("SetupWizard > VPN branch", () => {
  const MARK_DONE = "meshtown.homeSetup";
  async function toVpn(state) {
    mounted = mountWizard({
      mark: "browser", scope: "system", config: baseConfig({ tunnel: { available: true } }),
      state: state ?? baseState({ tunnel: TUNNEL, socks: { enabled: true, listen: "127.0.0.1:1080" } }),
    });
    await click(mounted.wrapper, "#os-windows");
    await click(mounted.wrapper, "#mode-tunnel");
    return mounted.wrapper;
  }

  it("VPN off: Turn on VPN is the primary button, Finish is a link", async () => {
    const wrapper = await toVpn();
    expect(wrapper.get("#tunnel-turn-on").classes()).toContain("btn-primary");
    expect(wrapper.find("#wizard-next").exists()).toBe(false);
    const link = wrapper.get("#wizard-finish-novpn");
    expect(link.text()).toBe("Finish without VPN");
    expect(link.classes()).toContain("link-more");
    await link.trigger("click");
    await flushPromises();
    expect(localStorage.getItem(MARK_DONE)).toBe("done");
  });

  it("empty list: the reason is text, not a tooltip", async () => {
    const wrapper = await toVpn();
    expect(wrapper.get("#app-need-one").text()).toBe("Add an app, or choose All apps");
    const btn = wrapper.get("#tunnel-turn-on");
    expect(btn.attributes("disabled")).toBeDefined();
    expect(btn.attributes("title")).toBeUndefined();
    expect(btn.attributes("aria-describedby")).toBe("app-need-one");
  });

  it("state in words", async () => {
    let wrapper = await toVpn();
    expect(wrapper.get("#tunnel-state").text()).toBe("VPN is off — nothing goes through Mesh Town yet.");
    unmountWizard(mounted);
    const on = baseState({ tunnel: { enabled: true, status: "on", iface: null, error: null }, socks: { enabled: true, listen: "127.0.0.1:1080" } });
    wrapper = await toVpn(on);
    expect(wrapper.get("#tunnel-done").text()).toBe("VPN is on. You can close this page.");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
    expect(wrapper.get("#wizard-next").text()).toBe("Finish");
    expect(wrapper.get("#wizard-next").classes()).toContain("btn-primary");
    expect(wrapper.find("#wizard-finish-novpn").exists()).toBe(false);
  });

  it("stop note", async () => {
    const wrapper = await toVpn();
    expect(wrapper.get("#tunnel-stop-note").text()).toContain("apps connect directly");
  });
});
