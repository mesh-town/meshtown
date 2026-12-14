/* "Sites I share": the form, the refusals, the row, the editor and "Stop sharing". */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api, ApiError } from "../core/api.ts";
import { baseConfig, baseState, mountSection, PEER_FULL } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const APP = { port: 80, name: "luci", for: "all" };
const WIKI = { name: "wiki.corp.example", ports: [443, 80], for: "all" };
const DOCS = { name: "docs.corp.example", ports: [443], for: [PEER_FULL] };
const NODE_ROW = (site, state = "ok") => ({ name: site.name, ports: site.ports, state });
const USED = { node: PEER_FULL, name: "other.example" };
let mounted;

afterEach(() => { mounted.wrapper.unmount(); api.mockReset(); });

function mountSites(sites = [WIKI, DOCS], states = {}) {
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: baseState({ ports: { published: [], network: [], own_sites: sites.map((s) => NODE_ROW(s, states[s.name])), network_sites: [] } }),
    config: baseConfig({ ports: { published: [APP], devices: [], sites, used_sites: [USED], opened: [] } }),
  });
  return mounted.wrapper;
}

const lastPorts = () => api.mock.calls.at(-1)[2].config.ports;
const rowsOf = (w) => w.findAll("#sites-own-tbody tr[data-site-row]");

async function fill(w, name, ports) {
  await w.get("#site-add-name").setValue(name);
  if (ports !== undefined) await w.get("#site-add-ports").setValue(ports);
}

async function share(w) {
  await w.get("#site-add-btn").trigger("click");
  await flushPromises();
}

describe("the card", () => {
  it("shows the form with the ports 443, 80, no audience chosen, and the two hints", () => {
    const w = mountSites([]);
    expect(w.get("#site-add-ports").element.value).toBe("443, 80");
    expect(w.get("label[for=site-add-name]").text()).toBe("Site name");
    expect(w.get("#site-add-name").attributes("placeholder")).toBe("wiki.corp.example");
    expect(w.get("#site-add-audience-all").element.checked).toBe(false);
    expect(w.get("#site-add-audience-nodes").element.checked).toBe(false);
    expect(w.get("#site-add-btn").text()).toBe("Share site");
    expect(w.text()).toContain("All members can see this name. Only the members you choose can open it.");
    expect(w.text()).toContain("When you stop sharing, open connections close at once.");
    expect(w.get("#sites-own-tbody").text()).toBe("— no site shared");
  });

  it("is placed after the two ports cards", () => {
    const titles = mountSites().findAll("h2.ui-card-title").map((h) => h.text());
    expect(titles.indexOf("Sites I share")).toBeGreaterThan(titles.indexOf("Ports I share"));
  });

  it("each_site_state_has_its_text: every row shows the text of its state", () => {
    const sites = [WIKI, DOCS, { ...WIKI, name: "a.example" }, { ...WIKI, name: "b.example" }, { ...WIKI, name: "c.example" }];
    const w = mountSites(sites, { [WIKI.name]: "ok", [DOCS.name]: "no_answer", "a.example": "unknown", "b.example": "closed_address", "c.example": "future_state" });
    const cells = rowsOf(w).map((r) => r.get("td[data-label='Last check']").text());
    expect(cells).toEqual([
      "the site answered", "the site did not answer", "not checked yet",
      "The name leads to an address that cannot be shared. Turn off VPN mode on this computer to share this site.", "not checked yet",
    ]);
  });

  it("a row shows the name, the ports and the audience, and the buttons Edit and Stop sharing", () => {
    const rows = rowsOf(mountSites());
    expect(rows[0].text()).toContain("wiki.corp.example");
    expect(rows[0].get("td[data-label='Ports']").text()).toBe("443, 80");
    expect(rows[0].get("td[data-label='Shared with']").text()).toBe("all members");
    expect(rows[1].get("td[data-label='Shared with']").text()).toBe("peer-one");
    expect(rows[0].get("[data-site-edit]").text()).toBe("Edit");
    expect(rows[0].get("[data-site-stop]").text()).toBe("Stop sharing");
  });
});

describe("share", () => {
  it("share_needs_audience: no choice — the text under the form and no request", async () => {
    const w = mountSites([]);
    await fill(w, "wiki.corp.example");
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("Choose who can open the site.");
    expect(api).not.toHaveBeenCalled();
  });

  it("share_needs_audience: Selected members with nobody ticked is the same error", async () => {
    const w = mountSites([]);
    await fill(w, "wiki.corp.example");
    await w.get("#site-add-audience-nodes").setValue();
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("Choose who can open the site.");
    expect(api).not.toHaveBeenCalled();
  });

  it("share_writes_sites_only: the new entry is added, the other lists stay as they were", async () => {
    const w = mountSites([WIKI]);
    await fill(w, " Docs.Corp.Example. ", "443 443 80");
    await w.get("#site-add-audience-all").setValue();
    await share(w);
    expect(api).toHaveBeenCalledTimes(1);
    expect(api.mock.calls[0].slice(0, 2)).toEqual(["PUT", "/api/config"]);
    const ports = lastPorts();
    expect(ports.sites).toEqual([WIKI, { name: "docs.corp.example", ports: [443, 80], for: "all" }]);
    expect(ports.published).toEqual([APP]);
    expect(ports.used_sites).toEqual([USED]);
    expect(ports.opened).toEqual([]);
  });

  it("a chosen member goes into the entry as a full id; success clears the form and says Saved", async () => {
    const w = mountSites([]);
    await fill(w, "docs.corp.example", "8443");
    await w.get("#site-add-audience-nodes").setValue();
    await w.get('#site-add-audience-list [data-port-audience-node="' + PEER_FULL + '"]').setValue(true);
    await share(w);
    expect(lastPorts().sites).toEqual([{ name: "docs.corp.example", ports: [8443], for: [PEER_FULL] }]);
    expect(w.get("#site-add-name").element.value).toBe("");
    expect(w.get("#site-add-ports").element.value).toBe("443, 80");
    expect(w.get("#site-add-audience-all").element.checked).toBe(false);
    expect(w.get("#sites-status").text()).toBe("Saved");
    expect(w.get("#ports-status").text()).toBe("");
  });

  it("taken_name_shows_error: a name that is in the list gives no request", async () => {
    const w = mountSites([WIKI]);
    await fill(w, "WIKI.corp.example");
    await w.get("#site-add-audience-all").setValue();
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("Site wiki.corp.example is already shared.");
    expect(api).not.toHaveBeenCalled();
  });

  it("an empty name is an error", async () => {
    const w = mountSites([]);
    await w.get("#site-add-audience-all").setValue();
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("Write the name of the site.");
    expect(api).not.toHaveBeenCalled();
  });

  it("bad_ports_show_error: empty, 0, 65536, 17 ports and letters give the same text and no request", async () => {
    const w = mountSites([]);
    await w.get("#site-add-audience-all").setValue();
    for (const bad of ["", "0", "65536", Array.from({ length: 17 }, (_, i) => i + 1).join(" "), "https"]) {
      await fill(w, "a.example", bad);
      await share(w);
      expect(w.get("#site-add-error").text()).toBe("Write 1 to 16 ports, each from 1 to 65535, for example 443, 80.");
    }
    expect(api).not.toHaveBeenCalled();
  });

  it("node_refusal_is_shown_at_the_form: the text of the node stays, the form is not cleared", async () => {
    const w = mountSites([]);
    api.mockRejectedValue(new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.sites", message: "site name \"x\" is not a valid host name" }] }));
    await fill(w, "x", "443");
    await w.get("#site-add-audience-all").setValue();
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("site name \"x\" is not a valid host name");
    expect(w.get("#site-add-name").element.value).toBe("x");
    expect(w.get("#sites-status").text()).toBe("");
  });

  it("the name and the text of the node are shown as text, not as markup", async () => {
    const w = mountSites([]);
    api.mockRejectedValue(new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.sites", message: "<b>bad</b>" }] }));
    await fill(w, "<i>x</i>", "443");
    await w.get("#site-add-audience-all").setValue();
    await share(w);
    expect(w.get("#site-add-error").text()).toBe("<b>bad</b>");
    expect(w.find("#site-add-error b").exists()).toBe(false);
  });
});
