/* The line over "Ports shared with you": shown when this browser does not use Mesh Town yet and there are rows. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../core/api.ts";
import { browserProbe, resetBrowserProbe } from "../home/browser/use-browser-probe.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const ROW = { node: "ab", node_name: "finch", online: true, port: 80, name: "luci", published: true, opened: null, web_url: "http://finch.meshtown" };
const HINT = "This browser doesn't use Mesh Town yet, so these links don't open.";

let mounted;

function show(probe, rows = [ROW]) {
  browserProbe.state = probe;
  browserProbe.checkedAt = Date.now();
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: baseState({ socks: { enabled: true }, ports: { published: [], network: rows } }),
    config: baseConfig({ ports: { published: [], opened: [] } }),
  });
  return mounted.wrapper;
}

afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
  resetBrowserProbe();
});

describe("the browser line over the shared ports", () => {
  it("not connected with rows: the line and the link to Home", () => {
    const line = show("not-connected").find("#ports-browser-off");
    expect(line.text()).toContain(HINT);
    expect(line.text()).toContain("Connect this browser on the \"Home\" tab.");
    expect(line.get("a").attributes("href")).toBe("#home");
  });

  it("connected: no line", () => {
    expect(show("connected").find("#ports-browser-off").exists()).toBe(false);
  });

  it("unknown: no line", () => {
    expect(show("unknown").find("#ports-browser-off").exists()).toBe(false);
  });

  it("not connected, no rows: no line", () => {
    expect(show("not-connected", []).find("#ports-browser-off").exists()).toBe(false);
  });
});
