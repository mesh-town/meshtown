// Component tests of the "Log" section.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { navigateTo } from "../common/navigate.ts";
import { setToken } from "../core/token.ts";
import { mountSection } from "../testing/section.mjs";
import LogSection from "./LogSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));
vi.mock("../common/navigate.ts", () => ({ navigateTo: vi.fn() }));

const REPLY = { lines: [{ seq: 1, t: 0.5, tag: "net", text: "first" }, { seq: 2, t: 1.5, tag: "web", text: "second" }] };
let mounted;

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  mounted.wrapper.unmount();
  vi.useRealTimers();
});

const mountLog = async (detail) => {
  mounted = mountSection(LogSection, detail);
  await flushPromises();
  return mounted;
};

describe("LogSection", () => {
  it("the Log tab is open — response lines in role=log", async () => {
    api.mockResolvedValue(REPLY);
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log" });
    expect(api).toHaveBeenCalledWith("GET", expect.stringContaining("/api/log"));
    const lines = wrapper.get("[role=log]").findAll(".log-line");
    expect(lines.map((l) => l.text())).toEqual([expect.stringContaining("first"), expect.stringContaining("second")]);
  });

  it("\"Pause\" switches to \"Resume\" and back", async () => {
    api.mockResolvedValue(REPLY);
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log" });
    const btn = wrapper.get("#log-pause-btn");
    expect(btn.text()).toBe("Pause");
    await btn.trigger("click");
    expect(btn.text()).toBe("Resume");
    await btn.trigger("click");
    expect(btn.text()).toBe("Pause");
  });

  it("\"Download support report\" goes to the report address with the token and the hint is shown", async () => {
    api.mockResolvedValue(REPLY);
    setToken("tok en");
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log" });
    expect(wrapper.get("#log-report-btn").text()).toBe("Download support report");
    expect(wrapper.get("#log-report-hint").text()).toContain("It hides keys, invite codes and page links");
    await wrapper.get("#log-report-btn").trigger("click");
    expect(navigateTo).toHaveBeenCalledWith(expect.stringMatching(/^\/api\/support-report\?d=[a-z0-9]+&token=tok%20en$/));
  });

  it("another section — api is not called, neither at once nor on the timer", async () => {
    const { wrapper } = await mountLog({ activeSection: "home" });
    await vi.advanceTimersByTimeAsync(3000);
    expect(api).not.toHaveBeenCalled();
    expect(wrapper.find("[role=log]").exists()).toBe(true);
  });

  it("\"Download the full log\" goes to the download address with the token via navigateTo", async () => {
    api.mockResolvedValue(REPLY);
    setToken("tok en");
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log" });
    await wrapper.get("#log-download-btn").trigger("click");
    expect(navigateTo).toHaveBeenCalledTimes(1);
    expect(navigateTo).toHaveBeenCalledWith(expect.stringMatching(/^\/api\/log\/download\?d=[a-z0-9]+&token=tok%20en$/));
  });

  it("no state yet — \"Loading log…\"", async () => {
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log", state: null });
    expect(wrapper.text()).toContain("Loading log…");
  });

  it("a non-network polling failure — the line \"Couldn't update the log: …\", a network one — silently", async () => {
    api.mockRejectedValue(Object.assign(new Error("Node is not responding"), { status: 0 }));
    const { wrapper } = await mountLog({ activeSection: "network", diagTab: "log" });
    expect(wrapper.find("#log-poll-error").exists()).toBe(false);
    api.mockRejectedValue(Object.assign(new Error("Node responded with an error (code 500)"), { status: 500 }));
    await vi.advanceTimersByTimeAsync(1000);
    expect(wrapper.get("#log-poll-error").text()).toBe("Couldn't update the log: node responded with an error (code 500)");
  });
});
