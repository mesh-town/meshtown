/* The choice group: one button of a few is picked; the DOM keeps the group id, the button ids and `aria-pressed`. */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ChoiceGroup from "./ChoiceGroup.vue";

const OPTIONS = [
  { id: "a", domId: "opt-a", label: "Alpha", note: "First note" },
  { id: "b", domId: "opt-b", label: "Beta" },
];
const setup = (picked = "a", extra = {}) => mount(ChoiceGroup, { props: { groupId: "grp", labelId: "lbl", options: OPTIONS, picked, ...extra } });

describe("ChoiceGroup", () => {
  it("emits pick with option id", async () => {
    const wrapper = setup();
    await wrapper.get("#opt-b").trigger("click");
    expect(wrapper.emitted("pick")).toEqual([["b"]]);
  });

  it("marks only picked option aria-pressed", () => {
    const wrapper = setup("b");
    expect(wrapper.get("#opt-a").attributes("aria-pressed")).toBe("false");
    expect(wrapper.get("#opt-b").attributes("aria-pressed")).toBe("true");
  });

  it("keeps the group id, label link and note", () => {
    const wrapper = setup();
    const group = wrapper.get("#grp");
    expect(group.attributes("aria-labelledby")).toBe("lbl");
    expect(group.classes()).toContain("ui-choice--tiles");
    expect(wrapper.get("#opt-a .tile-note").text()).toBe("First note");
  });

  it("renders a warn line only for an option that has one", () => {
    const wrapper = setup("a", { options: [{ ...OPTIONS[0], warn: "Careful." }, { ...OPTIONS[1], note: "Second" }] });
    expect(wrapper.get("#opt-a .tile-warn").text()).toBe("Careful.");
    expect(wrapper.find("#opt-b .tile-warn").exists()).toBe(false);
  });

  it("uses the grid layout and passes data attributes on request", () => {
    const options = [{ id: "m", domId: "os-m", label: "Mac", data: { "data-os": "m" } }];
    const wrapper = setup("m", { layout: "grid", options });
    expect(wrapper.get("#grp").classes()).toContain("ui-choice--grid");
    expect(wrapper.get("#os-m").attributes("data-os")).toBe("m");
  });
});
