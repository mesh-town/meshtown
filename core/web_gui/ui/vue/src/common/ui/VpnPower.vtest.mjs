/* The virtual-network power block: one case per state of the table (title, which button, locked with a reason). */

import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../core/api.ts";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import { VPN_POWER_OFF_NOTE, VPN_POWER_OFF_NOTE_PROXY } from "../pac-texts.ts";
import VpnPower from "./VpnPower.vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const EXIT = [{ id: "bob", id_full: "bob-full", name: "Bob", active: true }];
let mounted;
const mount = (tunnel, { exits = [], mode = "all", props = {}, socks = { enabled: false, listen: "" }, routeState = undefined } = {}) => (mounted = mountSection(VpnPower, {
  props: { context: "wizard", ...props },
  state: baseState({ tunnel: { enabled: false, status: "off", iface: null, error: null, ...tunnel }, route: { exits, ...(routeState ? { state: routeState } : {}) }, socks }),
  config: baseConfig({ tunnel: { available: true, apps_mode: mode, apps: mode === "selected" ? ["a.exe"] : [] } }),
}));
const title = (w) => w.get("#tunnel-state").text();

afterEach(() => { mounted.wrapper.unmount(); api.mockReset(); });

describe("VpnPower", () => {
  it("off: the title, the note and the main button", () => {
    const { wrapper } = mount({});
    expect(title(wrapper)).toBe("The virtual network is off");
    expect(wrapper.text()).toContain(VPN_POWER_OFF_NOTE);
    const btn = wrapper.get("#tunnel-turn-on");
    expect(btn.text()).toBe("Turn on the virtual network");
    expect(btn.classes()).toContain("btn-primary");
    expect(btn.element.disabled).toBe(false);
  });

  it("off with the proxy on says only set-up apps go through", () => {
    const { wrapper } = mount({}, { socks: { enabled: true, listen: "127.0.0.1:1080" } });
    expect(wrapper.get(".vpn-power__note").text()).toBe(VPN_POWER_OFF_NOTE_PROXY);
  });

  it("off with the proxy off keeps the direct note", () => {
    const { wrapper } = mount({}, { socks: { enabled: false, listen: "" } });
    expect(wrapper.get(".vpn-power__note").text()).toBe(VPN_POWER_OFF_NOTE);
  });

  it("off with a blocked reason: the button is locked and the reason is text beside it", () => {
    const { wrapper } = mount({}, { props: { blocked: "Add an app, or choose All apps" } });
    expect(wrapper.get("#tunnel-turn-on").element.disabled).toBe(true);
    expect(wrapper.get("#tunnel-turn-on").attributes("aria-describedby")).toBe("vpn-power-blocked");
    expect(wrapper.get("#vpn-power-blocked").text()).toBe("Add an app, or choose All apps");
  });

  it("starting: a spinner, the allow-it note, no button", () => {
    const { wrapper } = mount({ enabled: true, status: "starting" });
    expect(title(wrapper)).toBe("Turning on…");
    expect(wrapper.find(".spinner").exists()).toBe(true);
    expect(wrapper.text()).toContain("If the system asks for administrator rights, allow it.");
    expect(wrapper.find("button").exists()).toBe(false);
  });

  it("on with an exit: all apps / the chosen apps; wizard has no button, home has Turn off", () => {
    let { wrapper } = mount({ enabled: true, status: "on" }, { exits: EXIT });
    expect(title(wrapper)).toBe("The virtual network is on");
    expect(wrapper.text()).toContain("All apps go through Bob.");
    expect(wrapper.find("button").exists()).toBe(false);
    wrapper.unmount();
    ({ wrapper } = mount({ enabled: true, status: "on" }, { exits: EXIT, mode: "selected", props: { context: "home" } }));
    expect(wrapper.text()).toContain("The apps you chose go through Bob.");
    expect(wrapper.get("#tunnel-turn-off").text()).toBe("Turn off");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
  });

  it("on without an exit: the title says so and Choose an exit is the only action", async () => {
    const { wrapper } = mount({ enabled: true, status: "on" });
    expect(title(wrapper)).toBe("The virtual network is on — apps connect directly");
    expect(wrapper.text()).toContain("To send them through another member, choose an exit.");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
    await wrapper.get("#tunnel-choose-exit").trigger("click");
    expect(wrapper.emitted("exit")).toHaveLength(1);
  });

  it("the exit is offline: the title says what apps do, the note names the cause", () => {
    let { wrapper } = mount({ enabled: true, status: "on" }, { routeState: "unavailable", socks: { enabled: true, listen: "127.0.0.1:1080" } });
    expect(title(wrapper)).toBe("The virtual network is on — apps connect directly");
    expect(wrapper.get(".vpn-power__note").text()).toBe("Your exit is offline. Choose another exit.");
    wrapper.unmount();
    ({ wrapper } = mount({ enabled: true, status: "on" }, { routeState: "unavailable", socks: { enabled: true, listen: "127.0.0.1:1080", strict: true } }));
    expect(title(wrapper)).toBe("The virtual network is on — apps can't connect");
    expect(wrapper.get(".vpn-power__note").text()).toBe("Your exit is offline. Choose another exit.");
  });

  it("needs repair: the repair title, the note and a Repair button that calls the repair route", async () => {
    api.mockResolvedValue({});
    const { wrapper } = mount({ status: "needs_repair" });
    expect(title(wrapper)).toBe("The virtual network needs repair");
    expect(wrapper.get(".vpn-power__note").text()).toBe("Mesh Town did not restore your network settings after its previous run. Click \"Repair\" to restore them.");
    expect(wrapper.find("#tunnel-turn-on").exists()).toBe(false);
    await wrapper.get("#tunnel-repair").trigger("click");
    expect(api).toHaveBeenCalledWith("POST", "/api/tunnel/repair");
  });

  it("error: the reason, Try again, and the proxy link in the wizard only", async () => {
    let { wrapper } = mount({ status: "error", error: "no rights" });
    expect(title(wrapper)).toBe("Couldn't turn on the virtual network");
    expect(wrapper.text()).toContain("no rights");
    expect(wrapper.get("#tunnel-turn-on").text()).toBe("Try again");
    await wrapper.get("#tunnel-use-proxy").trigger("click");
    expect(wrapper.emitted("proxy")).toHaveLength(1);
    wrapper.unmount();
    ({ wrapper } = mount({ status: "error", error: "no rights" }, { props: { context: "home" } }));
    expect(wrapper.find("#tunnel-use-proxy").exists()).toBe(false);
  });

  it("quiet hides off, starting and error but keeps on and no-exit", () => {
    const quiet = (tunnel, exits = []) => { const { wrapper } = mount(tunnel, { exits, props: { quiet: true } }); const shown = wrapper.find("#vpn-power").exists(); wrapper.unmount(); return shown; };
    expect(quiet({})).toBe(false);
    expect(quiet({ enabled: true, status: "starting" })).toBe(false);
    expect(quiet({ status: "error", error: "x" })).toBe(false);
    expect(quiet({ enabled: true, status: "on" })).toBe(true);
    expect(quiet({ enabled: true, status: "on" }, EXIT)).toBe(true);
  });

  it("shows hold error under the switch", () => {
    const why = "cannot keep the VPN apps offline: Install nftables: no nft";
    const { wrapper } = mount({ hold_error: why });
    const line = wrapper.get("#vpn-power-hold-error");
    expect(line.text()).toBe(why);
    expect(line.classes()).toContain("field-error-text");
  });

  it("no hold error, no line", () => {
    const { wrapper } = mount({ hold_error: null });
    expect(wrapper.find("#vpn-power-hold-error").exists()).toBe(false);
  });
});
