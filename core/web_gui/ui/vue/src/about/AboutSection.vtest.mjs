/* The About section: name, version, site link, the update state, the update link and the command list. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { baseState, mountSection, OWN_VERSION } from "../testing/section.mjs";
import AboutSection from "./AboutSection.vue";

let mounted;
const setUa = (ua) => Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });

function release(tag) {
  return vi.fn(async () => ({ ok: true, json: async () => ({ tag_name: tag }) }));
}

async function mountAbout(fetchStub, state = baseState()) {
  vi.stubGlobal("fetch", fetchStub);
  mounted = mountSection(AboutSection, { state });
  await flushPromises();
  return mounted.wrapper;
}

beforeEach(() => localStorage.clear());
afterEach(() => {
  mounted.wrapper.unmount();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("AboutSection", () => {
  it("shows the name, the version and the site link", async () => {
    const wrapper = await mountAbout(release("v" + OWN_VERSION));
    expect(wrapper.get("#about-name").text()).toBe("Mesh Town");
    expect(wrapper.get("#about-version").text()).toBe("Version " + OWN_VERSION);
    const link = wrapper.get("#about-site");
    expect(link.attributes("href")).toBe("https://mesh-town.github.io/");
    expect(link.attributes("rel")).toBe("noopener");
    expect(link.attributes("target")).toBe("_blank");
  });

  it("without a version shows a dash", async () => {
    const state = baseState();
    state.node.version = null;
    const wrapper = await mountAbout(release("v" + OWN_VERSION), state);
    expect(wrapper.get("#about-version").text()).toBe("Version —");
  });

  it("a newer release: the status text and a Download link with the release page URL, commands listed", async () => {
    const wrapper = await mountAbout(release("v9.0.0"));
    expect(wrapper.get("#about-status").text()).toContain("Mesh Town 9.0.0 is available");
    const link = wrapper.get("#about-update");
    expect(link.text()).toBe("Download");
    expect(link.attributes("href")).toBe("https://github.com/mesh-town/meshtown-dist#readme");
    const commands = wrapper.get("#about-commands").text();
    expect(commands).toContain("brew upgrade meshtown");
    expect(commands).toContain("sudo apt update && sudo apt upgrade");
    expect(commands).toContain("flatpak update");
    expect(commands).toContain("opkg update && opkg upgrade meshtown");
    expect(commands).toContain("apk update && apk upgrade meshtown");
  });

  it("the same version: the latest-version text, no #about-update", async () => {
    const wrapper = await mountAbout(release("v" + OWN_VERSION));
    expect(wrapper.get("#about-status").text()).toBe("This is the latest version.");
    expect(wrapper.find("#about-update").exists()).toBe(false);
  });

  it("a failed request: could-not-check text, Check again fetches a second time", async () => {
    const stub = vi.fn(async () => {
      throw new Error("offline");
    });
    const wrapper = await mountAbout(stub);
    expect(wrapper.get("#about-status").text()).toBe("Could not check for updates.");
    expect(stub).toHaveBeenCalledTimes(1);
    await wrapper.get("#about-check").trigger("click");
    await flushPromises();
    expect(stub).toHaveBeenCalledTimes(2);
  });

  it("Android user agent: Update link to the APK URL, no commands list", async () => {
    setUa("Mozilla/5.0 (Linux; Android 14) Chrome/120 Mobile MeshTownApp/Android");
    const wrapper = await mountAbout(release("v9.0.0"));
    const link = wrapper.get("#about-update");
    expect(link.text()).toBe("Update");
    expect(link.attributes("href")).toBe("https://github.com/mesh-town/meshtown-dist/raw/main/android/meshtown.apk");
    expect(wrapper.find("#about-commands").exists()).toBe(false);
  });

  it("a dismissed banner version still shows the update in About", async () => {
    localStorage.setItem("update-dismissed-9.0.0", "1");
    const wrapper = await mountAbout(release("v9.0.0"));
    expect(wrapper.get("#about-status").text()).toContain("9.0.0 is available");
    expect(wrapper.find("#about-update").exists()).toBe(true);
  });
});
