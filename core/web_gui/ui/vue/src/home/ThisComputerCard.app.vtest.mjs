/* `home/ThisComputerCard.vue` inside the Android app (the user agent carries `MeshTownApp/`): the line says "phone";
 * on a desktop it says "computer". */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { baseState, mountSection } from "../testing/section.mjs";
import ThisComputerCard from "./ThisComputerCard.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let mounted;
const setUa = (ua) => Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });

beforeEach(() => localStorage.clear());
afterEach(() => {
  mounted.wrapper.unmount();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("ThisComputerCard in the app", () => {
  it("app line: the line names the phone and the name, no switch, no word \"computer\"", () => {
    setUa("Mozilla/5.0 (Linux; Android 14) Chrome/120 Mobile MeshTownApp/Android");
    mounted = mountSection(ThisComputerCard, { state: baseState() });
    expect(mounted.wrapper.get("#home-computer-line").text()).toMatch(/^This phone's name in ".*": finch-unwary\. Change$/);
    expect(mounted.wrapper.get("#home-computer-change").attributes("href")).toBe("#peers/main/device");
    expect(mounted.wrapper.find("#field-exit-enabled").exists()).toBe(false);
    expect(mounted.wrapper.get("#home-computer").text()).not.toContain("computer");
  });

  it("on a desktop the line speaks of this computer", () => {
    mounted = mountSection(ThisComputerCard, { state: baseState() });
    expect(mounted.wrapper.get("#home-computer-line").text()).toContain("this computer");
  });
});
