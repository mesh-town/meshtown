/* The setup wizard inside the iOS app (user agent with `MeshTownApp/iOS`): the path is join, exit, name;
 * the last screen asks for the phone name and "Finish" saves it. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../../core/api.ts";
import { apiTable } from "../../testing/section.mjs";
import { MARK_KEY, click, mountWizard, progress, step, unmountWizard } from "../../testing/wizard.mjs";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const IOS_UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 MeshTownApp/iOS";
let mounted;

beforeEach(() => {
  api.mockReset();
});
afterEach(() => unmountWizard(mounted));

async function mountName() {
  mounted = mountWizard({ ua: IOS_UA, label: "family" });
  await click(mounted.wrapper, "#wizard-next");
  return mounted.wrapper;
}

function nameCalls() {
  return api.mock.calls.filter((c) => c[2] && c[2].config && c[2].config.node);
}

describe("inside the iOS app", () => {
  it("the path is join, exit, name with Finish on the last step", async () => {
    mounted = mountWizard({ ua: IOS_UA, label: "family" });
    expect(step(mounted.wrapper)).toBe("exit");
    await click(mounted.wrapper, "#wizard-next");
    expect([step(mounted.wrapper), progress(mounted.wrapper)]).toEqual(["name", "Step 3 of 3"]);
    expect(mounted.wrapper.get("#wizard-next").text()).toBe("Finish");
    expect(mounted.wrapper.text()).not.toContain("Connect");
  });

  it("the name step shows the current name, the label and the hint", async () => {
    const wrapper = await mountName();
    expect(wrapper.get("#wizard-name").element.value).toBe("finch-unwary");
    expect(wrapper.get('label[for="wizard-name"]').text()).toBe("This phone's name");
    expect(wrapper.text()).toContain("Members see this name. Use a name they know, for example “Anna, iPhone”.");
    expect(wrapper.find("#home-phone-card").exists()).toBe(false);
  });

  it("Finish sends the typed name and closes the wizard", async () => {
    api.mockImplementation(apiTable({ "PUT /api/config": (body) => ({ config: body.config, rev: 2 }) }));
    const wrapper = await mountName();
    await wrapper.get("#wizard-name").setValue("Anna, iPhone");
    await click(wrapper, "#wizard-next");
    await flushPromises();
    expect(nameCalls()).toHaveLength(1);
    expect(nameCalls()[0][2].config.node.name).toBe("Anna, iPhone");
    expect(localStorage.getItem(MARK_KEY)).toBe("done");
  });

  it("an empty name makes Finish inactive", async () => {
    const wrapper = await mountName();
    await wrapper.get("#wizard-name").setValue("   ");
    expect(wrapper.get("#wizard-next").attributes("disabled")).toBeDefined();
    await wrapper.get("#wizard-next").trigger("click");
    await flushPromises();
    expect(nameCalls()).toHaveLength(0);
    expect(localStorage.getItem(MARK_KEY)).not.toBe("done");
  });

  it("an API error shows the error text and keeps the wizard open", async () => {
    api.mockImplementation(async () => { throw new Error("boom"); });
    const wrapper = await mountName();
    await wrapper.get("#wizard-name").setValue("Anna, iPhone");
    await click(wrapper, "#wizard-next");
    await flushPromises();
    expect(wrapper.get("#wizard-name-status").text()).not.toBe("");
    expect(step(wrapper)).toBe("name");
    expect(localStorage.getItem(MARK_KEY)).not.toBe("done");
  });
});
