/* The wizard exit screen of a town with no other member: the invite replaces the exit list. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import StepExit from "./StepExit.vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let mounted;
beforeEach(() => localStorage.clear());
afterEach(() => mounted.wrapper.unmount());

const alone = () => baseState({ peers: baseState().peers.filter((p) => p.self) });
const mount = (state) => (mounted = mountSection(StepExit, { state, config: baseConfig(), props: { inApp: false } }));

describe("StepExit alone", () => {
  it("creator alone sees Invite the first member", async () => {
    const { wrapper } = mount(alone());
    expect(wrapper.get("#wizard-q").text()).toBe("Invite the first member");
    expect(wrapper.get("#netkey-invite-btn").text()).toBe("Invite a member");
    expect(wrapper.get("#wizard-exit-alone-hint").text()).toBe("You can choose an exit when a member joins.");
    expect(wrapper.get("#wizard-exit-skip").text()).toBe("Skip this step");
    expect(wrapper.find("#exit-list").exists()).toBe(false);
    await wrapper.get("#wizard-exit-skip").trigger("click");
    expect(wrapper.emitted("skip")).toHaveLength(1);
  });

  it("lone creator sees exactly one Invite a member button", () => {
    const { wrapper } = mount(alone());
    const buttons = wrapper.findAll("button").filter((b) => b.text() === "Invite a member");
    expect(buttons).toHaveLength(1);
    expect(buttons[0].attributes("id")).toBe("netkey-invite-btn");
  });

  it("a joined member switches to the exit list", () => {
    const { wrapper } = mount(baseState());
    expect(wrapper.find("#wizard-exit-alone").exists()).toBe(false);
    expect(wrapper.find("#exit-list").exists()).toBe(true);
  });
});
