/* The wizard offers the VPN tile only where the VPN can be turned on (`tunnel.available`) and the page is open on Windows or macOS. */

import { flushPromises } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../core/api.ts";
import { baseConfig, baseState } from "../../testing/section.mjs";
import { LINUX_FIREFOX, MAC_CHROME, WINDOWS_EDGE, click, mountWizard, rows, unmountWizard } from "../../testing/wizard.mjs";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const TUNNEL = { enabled: false, status: "off", iface: null, error: null };
const STATE = () => baseState({ tunnel: TUNNEL, socks: { enabled: true, listen: "127.0.0.1:1080" } });
let mounted;
const mount = (opts = {}) => (mounted = mountWizard({
  mark: "browser", scope: "system", ua: WINDOWS_EDGE, state: STATE(), config: baseConfig({ tunnel: { available: true } }), ...opts,
}));
const tileNotes = (wrapper) => wrapper.findAll("#scope-seg .tile-note").map((n) => n.text());

afterEach(() => unmountWizard(mounted));

describe("SetupWizard > the one question", () => {
  it("Windows and an available VPN: three tiles with a line inside each", () => {
    const { wrapper } = mount();
    expect(wrapper.findAll("#scope-seg .btn").map((b) => b.attributes("id"))).toEqual(["scope-browser", "scope-system", "scope-tunnel"]);
    expect(tileNotes(wrapper)).toHaveLength(3);
    expect(wrapper.get("#wizard-q-scope").text()).toBe("How to use Mesh Town");
  });

  it("the VPN tile carries the administrator-rights warning until the VPN runs", () => {
    const { wrapper } = mount();
    expect(wrapper.get("#scope-tunnel .tile-warn").text()).toBe("Administrator rights required.");
    expect(wrapper.findAll("#scope-seg .tile-warn")).toHaveLength(1);
    unmountWizard(mounted);
    const on = baseState({ tunnel: { enabled: true, status: "on", iface: null, error: null }, socks: { enabled: true, listen: "127.0.0.1:1080" } });
    const running = mount({ state: on });
    expect(running.wrapper.find("#scope-tunnel .tile-warn").exists()).toBe(false);
  });

  it("the Details line sits in the scope row under the tiles", () => {
    const { wrapper } = mount();
    expect(wrapper.get('[data-step="scope"] details#what-details summary').text()).toBe("Details");
  });

  it("offered_on_macos", () => {
    const { wrapper } = mount({ ua: MAC_CHROME });
    expect(wrapper.findAll("#scope-seg .btn").map((b) => b.attributes("id"))).toEqual(["scope-browser", "scope-system", "scope-tunnel"]);
  });

  it("offered_on_linux_page: the node decides", () => {
    const { wrapper } = mount({ ua: LINUX_FIREFOX });
    expect(wrapper.findAll("#scope-seg .btn").map((b) => b.attributes("id"))).toEqual(["scope-browser", "scope-system", "scope-tunnel"]);
  });

  it("not_offered_when_the_node_says_no, with no tunnel block either: two tiles", () => {
    for (const opts of [{ config: baseConfig({ tunnel: { available: false } }) }, { state: baseState({ socks: { enabled: true, listen: "127.0.0.1:1080" } }) }]) {
      const { wrapper } = mount(opts);
      expect(wrapper.findAll("#scope-seg .btn").map((b) => b.attributes("id"))).toEqual(["scope-browser", "scope-system"]);
      expect(tileNotes(wrapper)).toHaveLength(2);
      unmountWizard(mounted);
    }
  });

  it("the VPN tile opens the VPN panel without the system row; the strict choice sits inside the panel", async () => {
    const { wrapper } = mount();
    await click(wrapper, "#scope-tunnel");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(true);
    expect(wrapper.find("#os-seg").exists()).toBe(false);
    expect(wrapper.find("#tunnel-panel #strict-choice").exists()).toBe(true);
    expect(wrapper.find("#mode-seg").exists()).toBe(false);
    expect(rows(wrapper)).toEqual(["scope", "mode", "on"]);
  });

  it("the proxy tile shows the system and strict rows, no mode tiles", async () => {
    const { wrapper } = mount();
    await click(wrapper, "#scope-system");
    expect(wrapper.find("#os-seg").exists()).toBe(true);
    expect(wrapper.find("#strict-choice").exists()).toBe(true);
    expect(wrapper.find("#mode-seg").exists()).toBe(false);
  });

  it("the VPN branch keeps the three screens on the strip; the last row has its own heading", async () => {
    const { wrapper } = mount();
    await click(wrapper, "#scope-tunnel");
    expect(wrapper.findAll("#wizard-strip .ui-steps__item").map((li) => li.text().replace(/\s+/g, " "))).toEqual(["✓Join", "✓Exit", "3Browser"]);
    expect(wrapper.find("#wizard-q-on").text()).toBe("Last step: turn on the virtual network");
    expect(wrapper.find("#wz-app-list-q").exists()).toBe(false);
    expect(wrapper.get("#wz-app-list [role=radiogroup]").attributes("aria-labelledby")).toBe("wizard-q-mode");
    expect(wrapper.find("#wizard-q-on + #vpn-power").exists() || wrapper.find('[data-step="on"] #vpn-power').exists()).toBe(true);
  });
});

describe("SetupWizard > VPN branch", () => {
  const MARK_DONE = "meshtown.homeSetup";
  async function toVpn(state) {
    mount({ state: state ?? STATE() });
    await click(mounted.wrapper, "#scope-tunnel");
    return mounted.wrapper;
  }

  it("Virtual network off: Turn on the virtual network is the primary button, Finish is a link", async () => {
    const wrapper = await toVpn();
    expect(wrapper.get("#tunnel-turn-on").classes()).toContain("btn-primary");
    expect(wrapper.find("#wizard-next").exists()).toBe(false);
    const link = wrapper.get("#wizard-finish-novpn");
    expect(link.text()).toBe("Finish without the virtual network");
    expect(link.classes()).toContain("link-more");
    await link.trigger("click");
    await flushPromises();
    expect(localStorage.getItem(MARK_DONE)).toBe("done");
  });

  it("only chosen apps with an empty list: the reason is text, not a tooltip", async () => {
    const wrapper = await toVpn();
    await click(wrapper, "#wz-apps-only");
    expect(wrapper.get("#vpn-power-blocked").text()).toBe("Add an app, or choose All apps");
    const btn = wrapper.get("#tunnel-turn-on");
    expect(btn.attributes("disabled")).toBeDefined();
    expect(btn.attributes("title")).toBeUndefined();
    expect(btn.attributes("aria-describedby")).toBe("vpn-power-blocked");
    await wrapper.get("#wz-app-name").setValue("a.exe");
    await wrapper.get("#wz-app-list form").trigger("submit");
    await flushPromises();
    expect(wrapper.get("#tunnel-turn-on").element.disabled).toBe(false);
  });

  it("state in words", async () => {
    let wrapper = await toVpn();
    expect(wrapper.get("#tunnel-state").text()).toBe("The virtual network is off");
    unmountWizard(mounted);
    const exits = [{ id: "bob", id_full: "bob-full", name: "Bob", active: true }];
    const on = baseState({ tunnel: { enabled: true, status: "on", iface: null, error: null }, route: { exits }, socks: { enabled: true, listen: "127.0.0.1:1080" } });
    wrapper = await toVpn(on);
    expect(wrapper.get("#tunnel-state").text()).toBe("The virtual network is on");
    expect(wrapper.get("#vpn-power").text()).toContain("All apps go through Bob.");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
    expect(wrapper.get("#wizard-next").text()).toBe("Finish");
    expect(wrapper.get("#wizard-next").classes()).toContain("btn-primary");
    expect(wrapper.find("#wizard-finish-novpn").exists()).toBe(false);
  });

  it("starting: only Turning on, no is-on text, Finish is not the main button", async () => {
    const wrapper = await toVpn(baseState({ tunnel: { enabled: true, status: "starting", iface: null, error: null }, socks: { enabled: true, listen: "127.0.0.1:1080" } }));
    expect(wrapper.get("#tunnel-state").text()).toBe("Turning on…");
    expect(wrapper.get("#vpn-power").text()).not.toContain("is on");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
    expect(wrapper.find("#wizard-next").exists()).toBe(false);
    expect(wrapper.get("#wizard-finish-novpn").classes()).toContain("link-more");
  });

  it("the VPN panel has the strict choice and no stop note; choosing strict writes socks.strict", async () => {
    const wrapper = await toVpn();
    expect(wrapper.find("#tunnel-stop-note").exists()).toBe(false);
    expect(wrapper.find("#tunnel-panel #strict-choice").exists()).toBe(true);
    api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
    await click(wrapper, "#strict-on");
    const put = api.mock.calls.filter((c) => c[0] === "PUT").map((c) => c[2].config?.socks?.strict);
    expect(put).toContain(true);
  });
});

describe("SetupWizard > back to the proxy", () => {
  it("the proxy link of the VPN panel presses the proxy tile and opens the system and strict rows", async () => {
    mount({ state: baseState({ tunnel: { enabled: false, status: "error", iface: null, error: "no" }, socks: { enabled: true, listen: "127.0.0.1:1080" } }) });
    const { wrapper } = mounted;
    await click(wrapper, "#scope-tunnel");
    await click(wrapper, "#tunnel-use-proxy");
    expect(wrapper.get("#scope-system").attributes("aria-pressed")).toBe("true");
    expect(rows(wrapper)).toEqual(["scope", "os", "strict", "guide"]);
  });
});
