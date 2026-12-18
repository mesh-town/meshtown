/* Diagnostics asks the shared browser check once when it opens. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { mountSection } from "../testing/section.mjs";
import DiagnosticsSection from "./DiagnosticsSection.vue";
import * as probe from "../home/browser/use-browser-probe.ts";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));
vi.mock("../home/browser/use-browser-probe.ts", async (orig) => {
  const real = await orig();
  return { ...real, refreshProbe: vi.fn(async () => {}) };
});

let mounted;

beforeEach(() => {
  vi.useFakeTimers();
  api.mockResolvedValue({ lines: [] });
});
afterEach(() => {
  mounted.wrapper.unmount();
  vi.useRealTimers();
  location.hash = "";
});

describe("Diagnostics browser check", () => {
  it("opening Diagnostics asks for a probe once", async () => {
    mounted = mountSection(DiagnosticsSection, { activeSection: "network" });
    await flushPromises();
    expect(probe.refreshProbe).toHaveBeenCalledTimes(1);
  });
});
