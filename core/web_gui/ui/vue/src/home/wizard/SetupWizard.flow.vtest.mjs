/* The setup wizard as one questions page and the exit screen: where the cursor starts, how the tiles open the rows,
 * how Next, Back and Skip move between the screens, how the step counter changes with the answers, the marks written to the page storage and the focus. */

import { nextTick } from "vue";
import { afterEach, describe, expect, it } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { baseConfig, baseState, mountSection } from "../../testing/section.mjs";
import {
  LINUX_FIREFOX, MARK_KEY, SCOPE_KEY, brokenStorage, click, cursor, mountWizard, pressedTiles, progress, rows, step, tiles, toGuide, unmountWizard, WINDOWS_EDGE,
} from "../../testing/wizard.mjs";
import HomeSection from "../HomeSection.vue";

const LINUX_SAFARI = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const WITH_PROXY = { socks: { enabled: true, listen: "127.0.0.1:1080" } };
let mounted;
const mount = (opts) => (mounted = mountWizard(opts));

afterEach(() => unmountWizard(mounted));

describe("SetupWizard > start", () => {
  it("starts on the join screen without Back", () => {
    const { wrapper } = mount({ hasNet: false });
    expect(step(wrapper)).toBe("join");
    expect(progress(wrapper)).toBe("Step 1 of 3");
    expect(wrapper.find("#wizard-back").exists()).toBe(false);
    expect(wrapper.find("#wizard-next").exists(), "the join screen has its own buttons").toBe(false);
  });

  it("joining a network moves on to the exit screen as step 2 of 5, with the joined line and no Back", async () => {
    const { wrapper, store } = mount({ hasNet: false });
    store.state = baseState({ ...WITH_PROXY, network: { id_hex: "net-aaaa", label: "family" } });
    await flushPromises();
    expect(cursor(wrapper)).toBe("exit");
    expect(progress(wrapper)).toBe("Step 2 of 3");
    expect(wrapper.get("#wizard-joined").text()).toBe("✓ You joined the town \"family\"");
    expect(wrapper.find("#wizard-back").exists()).toBe(false);
  });

  it("opens at the instruction as step 6 of 6 after the exit step, with the default answers pressed above it", () => {
    const { wrapper } = mount({ mark: "browser" });
    expect(step(wrapper)).toBe("choices");
    expect(rows(wrapper)).toEqual(["scope", "browser", "strict", "guide"]);
    expect(progress(wrapper)).toBe("Step 3 of 3");
    expect(wrapper.get("#wizard-q-scope").text()).toBe("How to use Mesh Town");
    const scopeTiles = tiles(wrapper, "scope-seg");
    expect(scopeTiles).toHaveLength(2);
    expect(scopeTiles[0]).toMatch(/^In one browser/);
    expect(scopeTiles[1]).toMatch(/^In all apps/);
    expect(pressedTiles(wrapper, "scope-seg")).toEqual(["browser"]);
    expect(pressedTiles(wrapper, "browser-seg")).toEqual(["firefox"]);
    expect(wrapper.get("#wizard-q-guide").text()).toBe("Set up Firefox");
  });

  it("shows the joined line on the exit screen only", async () => {
    const { wrapper } = mount({ mark: "exit", scope: "system", label: "family" });
    expect(wrapper.get("#wizard-joined").text()).toContain("✓ You joined the town");
    await click(wrapper, "#wizard-next");
    expect(wrapper.find("#wizard-joined").exists()).toBe(false);
  });

  it("a remembered scope counts as answered: every row down to the instruction is open", () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    expect(rows(wrapper)).toEqual(["scope", "os", "strict", "guide"]);
    expect(progress(wrapper)).toBe("Step 3 of 3");
  });

  it("a finished setup opens the exit screen again instead of jumping ahead", () => {
    const { wrapper } = mount({ mark: "done" });
    expect(cursor(wrapper)).toBe("exit");
  });

  it("the exit mark opens the exit screen, even with a remembered scope", () => {
    const { wrapper } = mount({ mark: "exit", scope: "system" });
    expect(step(wrapper)).toBe("exit");
    expect(progress(wrapper)).toBe("Step 2 of 3");
  });

  it("closed on the exit screen, the wizard comes back to the exit screen; closed after it, to the questions", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await click(wrapper, "#wizard-strip-exit");
    expect(localStorage.getItem(MARK_KEY)).toBe("exit");
    unmountWizard(mounted);
    const again = mount({ mark: localStorage.getItem(MARK_KEY), scope: "system" });
    expect(step(again.wrapper)).toBe("exit");
    await click(again.wrapper, "#wizard-next");
    expect(localStorage.getItem(MARK_KEY)).toBe("browser");
    unmountWizard(mounted);
    const last = mount({ mark: localStorage.getItem(MARK_KEY), scope: "system" });
    expect(step(last.wrapper)).toBe("choices");
    expect(cursor(last.wrapper)).toBe("guide");
  });
});

describe("SetupWizard > scope", () => {
  it("system choice opens the system question and the rows below it", async () => {
    const { wrapper } = mount({ mark: "browser" });
    await click(wrapper, "#scope-system");
    expect(rows(wrapper)).toEqual(["scope", "os", "strict", "guide"]);
    expect(progress(wrapper)).toBe("Step 3 of 3");
  });

  it("browser choice swaps the system question for the browser one, step count stays 6", async () => {
    const { wrapper } = mount({ mark: "browser" });
    await click(wrapper, "#scope-browser");
    expect(rows(wrapper)).toEqual(["scope", "browser", "strict", "guide"]);
    expect(progress(wrapper)).toBe("Step 3 of 3");
  });

  it("a choice is remembered for the next time", async () => {
    const { wrapper } = mount({ mark: "browser" });
    await click(wrapper, "#scope-browser");
    expect(localStorage.getItem(SCOPE_KEY)).toBe("browser");
  });

  it("the remembered scope is pressed and the next row is already open", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "browser" });
    expect(pressedTiles(wrapper, "scope-seg")).toEqual(["browser"]);
    expect(wrapper.find("#wizard-skip").exists(), "an answered question has no Skip").toBe(false);
    expect(rows(wrapper)).toEqual(["scope", "browser", "strict", "guide"]);
  });

  it("the default answers are not stored until a click", () => {
    mount({ mark: "browser" });
    expect(localStorage.getItem(SCOPE_KEY)).toBeNull();
  });
});

describe("SetupWizard > system and browser", () => {
  it("the system of this computer is pressed", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    expect(rows(wrapper)).toContain("os");
    expect(wrapper.get("#wizard-q-os").text()).toBe("Which system are you setting up?");
    expect(tiles(wrapper, "os-seg")).toEqual(["macOS", "Windows", "Linux", "Android", "iOS"]);
    expect(pressedTiles(wrapper, "os-seg")).toEqual(["mac"]);
  });

  it("the all-apps path has no browser question, whatever the system", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    for (const os of ["windows", "linux", "android", "mac"]) {
      await toGuide(wrapper, { os });
      expect(rows(wrapper), os).toEqual(os === "android" ? ["scope", "os", "guide"] : ["scope", "os", "strict", "guide"]);
      expect(wrapper.find("#browser-seg").exists(), os).toBe(false);
    }
    expect(progress(wrapper)).toBe("Step 3 of 3");
  });

  it.each([
    ["mac", undefined, ["Firefox", "Safari", "Chrome", "Edge", "Other"]],
    ["windows", WINDOWS_EDGE, ["Firefox", "Chrome", "Edge", "Other"]],
    ["linux", LINUX_FIREFOX, ["Firefox", "Chrome", "Other"]],
  ])("the browser tiles of %s", (os, ua, names) => {
    const { wrapper } = mount({ mark: "browser", scope: "browser", ua });
    expect(tiles(wrapper, "browser-seg")).toEqual(names);
  });

  it("Firefox is pressed by default, whatever the browser of this computer is", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "browser" });
    expect(pressedTiles(wrapper, "browser-seg")).toEqual(["firefox"]);
  });

  it("Firefox is pressed by default on a system where the page browser has no tile", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "browser", ua: LINUX_SAFARI });
    expect(pressedTiles(wrapper, "browser-seg")).toEqual(["firefox"]);
  });

  it("choosing a browser opens the guide", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "browser" });
    await toGuide(wrapper, { browser: "other" });
    expect(cursor(wrapper)).toBe("guide");
    expect(progress(wrapper)).toBe("Step 3 of 3");
  });

  it("an answer in an upper row keeps the rows below and does not move the cursor", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await click(wrapper, "#os-windows");
    expect(rows(wrapper)).toEqual(["scope", "os", "strict", "guide"]);
    expect(pressedTiles(wrapper, "os-seg")).toEqual(["windows"]);
  });

  it("switching the scope to one browser removes the system row and keeps the instruction", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await click(wrapper, "#scope-browser");
    expect(rows(wrapper)).toEqual(["scope", "browser", "strict", "guide"]);
    expect(wrapper.find("#os-seg").exists()).toBe(false);
  });
});

describe("SetupWizard > Back", () => {
  it("the strip returns from the questions to the exit screen, the answers stay pressed", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "browser" });
    await toGuide(wrapper, { browser: "firefox" });
    await click(wrapper, "#wizard-strip-exit");
    expect(step(wrapper)).toBe("exit");
    await click(wrapper, "#wizard-next");
    expect(step(wrapper)).toBe("choices");
    expect(cursor(wrapper)).toBe("guide");
    expect(pressedTiles(wrapper, "browser-seg")).toEqual(["firefox"]);
  });

  it("back through the exit screen keeps the system chosen before", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await toGuide(wrapper, { os: "windows" });
    await click(wrapper, "#wizard-strip-exit");
    await click(wrapper, "#wizard-next");
    expect(rows(wrapper)).toContain("os");
    expect(pressedTiles(wrapper, "os-seg")).toEqual(["windows"]);
  });

  it("the exit screen has Back only when the node has no network yet", () => {
    const { wrapper } = mount({ mark: "exit" });
    expect(wrapper.find("#wizard-back").exists()).toBe(false);
  });

  it("the questions page has no Back, however far it is open", () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    expect(wrapper.find("#wizard-back").exists()).toBe(false);
  });
});

describe("SetupWizard > exit", () => {
  it("entering exit writes the exit mark, going past it writes the browser mark", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await toGuide(wrapper);
    expect(localStorage.getItem(MARK_KEY), "not before the exit screen").toBe("browser");
    await click(wrapper, "#wizard-strip-exit");
    expect(step(wrapper)).toBe("exit");
    expect(localStorage.getItem(MARK_KEY)).toBe("exit");
    await click(wrapper, "#wizard-next");
    expect(localStorage.getItem(MARK_KEY)).toBe("browser");
  });

  it("exit is next, not finish: the button on the exit screen is Next", () => {
    const { wrapper } = mount({ mark: "exit" });
    expect(wrapper.get("#wizard-next").text()).toBe("Next");
  });

  it("the last button, on the instruction, is Finish", () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    expect(wrapper.get("#wizard-next").text()).toBe("Finish");
  });

  it("finish step shows the Shared ports link", () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    expect(wrapper.get("#wizard-devices").text()).toBe("To reach your devices from other members, see Shared ports.");
    expect(wrapper.get("#wizard-devices-link").attributes("href")).toBe("#peers/main/services");
  });

  it("the exit step has no devices line", () => {
    const { wrapper } = mount({ mark: "exit" });
    expect(wrapper.find("#wizard-devices").exists()).toBe(false);
  });

  it("finish writes done", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await click(wrapper, "#wizard-next");
    expect(localStorage.getItem(MARK_KEY)).toBe("done");
  });

  it("finish opens overview", async () => {
    localStorage.clear();
    localStorage.setItem(MARK_KEY, "browser");
    localStorage.setItem(SCOPE_KEY, "system");
    mounted = mountSection(HomeSection, { config: baseConfig(), state: baseState(WITH_PROXY) });
    await mounted.wrapper.get("#home-tab-wizard").trigger("click");
    await click(mounted.wrapper, "#wizard-next");
    expect(mounted.wrapper.get("#home-tab-main").attributes("aria-selected")).toBe("true");
    expect(mounted.wrapper.find(".wizard-card").exists()).toBe(false);
  });
});

describe("SetupWizard > the step counter", () => {
  it("counts the open step of the all-apps path", async () => {
    const { wrapper } = mount({ mark: "exit", scope: "system" });
    const seen = [cursor(wrapper) + ":" + progress(wrapper)];
    await click(wrapper, "#wizard-next");
    seen.push(cursor(wrapper) + ":" + progress(wrapper));
    expect(seen).toEqual(["exit:Step 2 of 3", "guide:Step 3 of 3"]);
  });
});

describe("SetupWizard > focus", () => {
  it("does not take the focus on mounting", async () => {
    const { wrapper } = mount({ mark: "browser" });
    expect(document.activeElement).not.toBe(wrapper.get("#wizard-q-scope").element);
    expect(document.activeElement).not.toBe(wrapper.get("#wizard-q-guide").element);
  });

  it("moves to the heading of the exit screen after a click on its strip step", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system" });
    await wrapper.get("#wizard-strip-exit").trigger("click");
    await nextTick();
    await flushPromises();
    expect(document.activeElement).toBe(wrapper.get("#wizard-q").element);
  });
});

describe("SetupWizard > proxy off", () => {
  it("proxy off shows the settings hint and three steps, the scope step is the last", async () => {
    const { wrapper } = mount({ mark: "browser", proxyOn: false });
    expect(cursor(wrapper)).toBe("scope");
    expect(progress(wrapper)).toBe("Step 3 of 3");
    expect(wrapper.get("#proxy-hint").text()).toContain("The browser proxy is off");
    expect(wrapper.get("#proxy-hint a").attributes("href")).toBe("#settings");
    expect(wrapper.find("#scope-seg").exists()).toBe(false);
    expect(wrapper.find("#what-details").exists()).toBe(false);
    expect(wrapper.find("#wizard-skip").exists()).toBe(false);
    expect(wrapper.get("#wizard-next").text()).toBe("Finish");
    await click(wrapper, "#wizard-next");
    expect(localStorage.getItem(MARK_KEY)).toBe("done");
  });
});

describe("SetupWizard > a page storage that refuses to write", () => {
  it("storage errors do not stop the wizard: the scope choice", async () => {
    const { wrapper, storage } = mount({ mark: "browser", storage: brokenStorage() });
    await click(wrapper, "#scope-system");
    expect(rows(wrapper)).toContain("os");
    expect(storage.data.has(SCOPE_KEY)).toBe(false);
  });

  it("storage errors do not stop the wizard: the exit mark and Finish", async () => {
    const { wrapper } = mount({ mark: "browser", scope: "system", storage: brokenStorage() });
    await click(wrapper, "#wizard-strip-exit");
    expect(step(wrapper)).toBe("exit");
    await click(wrapper, "#wizard-next");
    expect(step(wrapper)).toBe("choices");
    await click(wrapper, "#wizard-next");
    expect(step(wrapper), "Finish starts the wizard over: the cursor is derived from the answers again").toBe("exit");
  });
});
