/* The address of a wizard step: `#home/<step>` follows the cursor and opens a step the user may go to. */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { click, mountWizard, step, unmountWizard } from "../../testing/wizard.mjs";

let mounted;
const mount = (opts) => (mounted = mountWizard({ mark: "exit", scope: "system", ...opts }));

beforeEach(() => history.replaceState(null, "", "#home"));
afterEach(() => {
  unmountWizard(mounted);
  history.replaceState(null, "", "#");
});

describe("SetupWizard > address", () => {
  it("shows the current step in the address and follows Next", async () => {
    const { wrapper } = mount();
    expect(location.hash).toBe("#home/exit");
    await click(wrapper, "#wizard-next");
    expect(step(wrapper)).toBe("choices");
    expect(location.hash).toBe("#home/guide");
  });

  it("opens the step named in the address when the user may go there", async () => {
    const { wrapper } = mount();
    await click(wrapper, "#wizard-next");
    expect(step(wrapper)).toBe("choices");
    history.replaceState(null, "", "#home/exit");
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    await flushPromises();
    expect(step(wrapper)).toBe("exit");
    expect(location.hash).toBe("#home/exit");
  });

  it("keeps the current step and corrects the address when the step is not open yet", async () => {
    const { wrapper } = mount();
    history.replaceState(null, "", "#home/on");
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    await flushPromises();
    expect(step(wrapper)).toBe("exit");
    expect(location.hash).toBe("#home/exit");
  });

  it("corrects an unavailable step in the address at load", () => {
    history.replaceState(null, "", "#home/guide");
    const { wrapper } = mount({ mark: null, scope: null });
    expect(step(wrapper)).toBe("exit");
    expect(location.hash).toBe("#home/exit");
  });

  it("leaves the address as the bare section when the wizard goes away", () => {
    mount();
    mounted.wrapper.unmount();
    expect(location.hash).toBe("#home");
    mounted = { wrapper: { unmount() {} } };
  });
});
