/* Diagnostics tabs: Status and Log; the Log tab draws the journal feed. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { mountSection } from "../testing/section.mjs";
import DiagnosticsSection from "./DiagnosticsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const REPLY = { lines: [{ seq: 1, t: 0.5, tag: "net", text: "first" }] };
let mounted;

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  mounted.wrapper.unmount();
  vi.useRealTimers();
  location.hash = "";
});

describe("Diagnostics shows Status and Log tabs", () => {
  it("two tabs, Status is selected by default and the journal is not drawn", async () => {
    api.mockResolvedValue(REPLY);
    mounted = mountSection(DiagnosticsSection, { activeSection: "network" });
    await flushPromises();
    const tabs = mounted.wrapper.findAll("#diag-tabs [role=tab]");
    expect(tabs.map((t) => t.text())).toEqual(["Status", "Log"]);
    expect(tabs.map((t) => t.attributes("aria-selected"))).toEqual(["true", "false"]);
    expect(mounted.wrapper.find("[role=log]").exists()).toBe(false);
  });

  it("the Log tab draws the journal feed", async () => {
    api.mockResolvedValue(REPLY);
    mounted = mountSection(DiagnosticsSection, { activeSection: "network", diagTab: "log" });
    await flushPromises();
    expect(mounted.wrapper.get("#diag-tab-log").attributes("aria-selected")).toBe("true");
    const lines = mounted.wrapper.get("[role=log]").findAll(".log-line");
    expect(lines.map((l) => l.text())).toEqual([expect.stringContaining("first")]);
  });

  it("a click on the Log tab writes the old #log address", async () => {
    api.mockResolvedValue(REPLY);
    mounted = mountSection(DiagnosticsSection, { activeSection: "network" });
    await flushPromises();
    await mounted.wrapper.get("#diag-tab-log").trigger("click");
    expect(location.hash).toBe("#log");
  });
});
