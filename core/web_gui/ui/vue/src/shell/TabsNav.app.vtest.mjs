/* The tab bar inside the Android app: no "Sites", "Diagnostics" and no network name block. */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { stubNarrow } from "../testing/narrow-media.mjs";
import TabsNav from "./TabsNav.vue";

let wrapper;
const setUa = (ua) => Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });

beforeEach(() => setUa("Mozilla/5.0 (Linux; Android 14) Chrome/120 Mobile MeshTownApp/Android"));
afterEach(() => {
  wrapper.unmount();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("TabsNav in the app", () => {
  it("four tabs, the desktop-only ones are absent", () => {
    wrapper = mount(TabsNav, { props: { active: "home" }, attachTo: document.body });
    expect(wrapper.findAll("[role=tab]").map((t) => t.text())).toEqual(["Home", "Towns", "Settings", "About"]);
  });

  it("no network name block", () => {
    wrapper = mount(TabsNav, { props: { active: "home" }, attachTo: document.body });
    expect(wrapper.find(".tabs-brand").exists()).toBe(false);
  });
});

describe("TabsNav in the app on a narrow screen", () => {
  it("no More menu; About is a tab", () => {
    stubNarrow(true);
    wrapper = mount(TabsNav, { props: { active: "home" }, attachTo: document.body });
    expect(wrapper.find(".tab-more").exists()).toBe(false);
    expect(wrapper.findAll("[role=tab]").map((t) => t.text())).toEqual(["Home", "Towns", "Settings", "About"]);
  });

  it("a desktop on a narrow screen keeps the More menu", () => {
    setUa("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/126.0.0.0 Safari/537.36");
    stubNarrow(true);
    wrapper = mount(TabsNav, { props: { active: "home" }, attachTo: document.body });
    expect(wrapper.find(".tab-more").exists()).toBe(true);
  });
});
