/* The Debug block of About: only in the phone and TV apps. The button opens the support report; a TV has no button. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount as mountCard } from "@vue/test-utils";
import { navigateTo } from "../common/navigate.ts";
import { setToken } from "../core/token.ts";
import { STORE_KEY } from "../core/store.ts";
import { netsStore } from "../testing/nets-store.mjs";
import { baseState, mountSection } from "../testing/section.mjs";
import AboutSection from "./AboutSection.vue";
import DebugCard from "./DebugCard.vue";

vi.mock("../common/navigate.ts", () => ({ navigateTo: vi.fn() }));

const HINT = "The file has the version, the state and the log of this phone. It shows network addresses, member names and the sites you opened. It hides keys, invite codes and page links. Send it only to the person who helps you.";
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 MeshTownApp/iOS";
const ANDROID = "Mozilla/5.0 (Linux; Android 14) Chrome/120 Mobile MeshTownApp/Android";
const HIDDEN = [
  ["the desktop window", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) MeshTownApp/Desktop"],
  ["a browser", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/120 Safari/537.36"],
];
const TV = ANDROID + " MeshTownTV";
let mounted;

async function mount(ua, card = DebugCard) {
  Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });
  vi.stubGlobal("fetch", vi.fn(async () => ({ ok: true, json: async () => ({}) })));
  mounted = mountSection(card, { state: baseState() });
  await flushPromises();
  return mounted.wrapper;
}

async function mountInTown(ua) {
  Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });
  vi.stubGlobal("fetch", vi.fn(async () => ({ ok: true, json: async () => ({}) })));
  const store = netsStore([{ id: "main", label: "Home", offers: [], exits: [] }]);
  mounted = { wrapper: mountCard(DebugCard, { global: { provide: { [STORE_KEY]: store } } }) };
  await flushPromises();
  return mounted.wrapper;
}

afterEach(() => {
  mounted.wrapper.unmount();
  vi.unstubAllGlobals();
  vi.mocked(navigateTo).mockClear();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("DebugCard", () => {
  it.each([["iPhone", IPHONE], ["Android", ANDROID]])("%s: the button and the hint, a click opens the report", async (_, ua) => {
    setToken("tok en");
    const wrapper = await mount(ua);
    expect(wrapper.get("#about-debug h2").text()).toBe("Debug");
    expect(wrapper.get("#about-debug .hint").text()).toBe(HINT);
    const button = wrapper.get("#about-share-log");
    expect(button.text()).toBe("Share log…");
    expect(navigateTo).not.toHaveBeenCalled();
    await button.trigger("click");
    expect(navigateTo).toHaveBeenCalledWith(expect.stringMatching(/^\/api\/support-report\?d=[a-z0-9]+&token=tok%20en$/));
  });

  it.each([["iPhone", IPHONE], ["Android", ANDROID]])("%s in a town: the button and the switch", async (_, ua) => {
    const wrapper = await mountInTown(ua);
    expect(wrapper.find("#about-share-log").exists()).toBe(true);
    expect(wrapper.find("#about-log-readers-main").exists()).toBe(true);
  });

  it("a TV in a town: only the switch", async () => {
    const wrapper = await mountInTown(TV);
    expect(wrapper.find("#about-debug h2").exists()).toBe(true);
    expect(wrapper.find("#about-log-readers-main").exists()).toBe(true);
    expect(wrapper.find("#about-share-log").exists()).toBe(false);
    expect(wrapper.text()).not.toContain(HINT);
  });

  it("a TV without a town: no block", async () => {
    const wrapper = await mount(TV);
    expect(wrapper.find("#about-debug").exists()).toBe(false);
  });

  it.each(HIDDEN)("%s: no block", async (_, ua) => {
    const wrapper = await mount(ua);
    expect(wrapper.find("#about-debug").exists()).toBe(false);
  });

  it("About has the block under its card", async () => {
    const wrapper = await mount(IPHONE, AboutSection);
    expect(wrapper.find("#about-share-log").exists()).toBe(true);
  });
});
