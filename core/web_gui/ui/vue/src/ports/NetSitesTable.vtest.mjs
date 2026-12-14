/* "Sites shared with you": the rows, "Use" with its question, "Stop using", a gone record and the texts of a refusal. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api, ApiError } from "../core/api.ts";
import { applySnapshot } from "../testing/snapshot.mjs";
import { baseConfig, baseState, mountSection, PEER2_FULL, PEER_FULL } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const WIKI = "wiki.corp.example";
const DOCS = "docs.corp.example";
const APP_AGENT = "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android";
const site = (over = {}) => ({ node: PEER_FULL, node_name: "peer-one", online: true, name: WIKI, ports: [443, 80], shared: true, used: false, last_error: null, ...over });
let mounted;

afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
  Reflect.deleteProperty(navigator, "userAgent");
});

const stateWith = (rows) => baseState({ ports: { published: [], network: [], own_sites: [], network_sites: rows } });

// The next reply of the node: the same page with other rows.
async function nextRows(rows) {
  applySnapshot(mounted.store, { state: stateWith(rows) });
  await flushPromises();
}

function mountNet(rows, used = []) {
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: stateWith(rows),
    config: baseConfig({ ports: { published: [], devices: [], sites: [], used_sites: used, opened: [] } }),
  });
  return mounted.wrapper;
}

const rowOf = (w, over = {}) => w.get(`[data-site-net-row="${over.node ?? PEER_FULL}/${over.name ?? WIKI}"]`);
const dialogText = () => document.querySelector("#confirm-body")?.textContent ?? "";
const usedPut = () => api.mock.calls.at(-1)[2].config.ports.used_sites;
const clickUse = (w, node = PEER_FULL, name = WIKI) => w.get(`[data-site-use="${node}/${name}"]`).trigger("click");
const clickStop = (w, node = PEER_FULL, name = WIKI) => w.get(`[data-site-stop-using="${node}/${name}"]`).trigger("click");

async function answer(id) {
  await flushPromises();
  document.querySelector(id).click();
  await flushPromises();
}

describe("the rows", () => {
  it("shows the name, the ports, the member and a Use button; the table has its heading", () => {
    const w = mountNet([site(), site({ node: PEER2_FULL, node_name: null, online: false, name: DOCS, ports: [8443] })]);
    expect(w.get("table[aria-label='Sites shared with you'] thead").text()).toBe("SitePortsMember");
    const first = rowOf(w);
    expect(first.get("td[data-label='Site']").text()).toBe(WIKI);
    expect(first.get("td[data-label='Ports']").text()).toBe("443, 80");
    expect(first.get("td[data-label='Member']").text()).toBe("peer-one");
    expect(first.get("button").text()).toBe("Use");
    const second = rowOf(w, { node: PEER2_FULL, name: DOCS });
    expect(second.get("td[data-label='Member']").text()).toContain("offline");
  });

  it("the empty card says so", () => {
    expect(mountNet([]).get("#sites-net-tbody").text()).toBe("— no member has shared a site with you");
  });

  it("a used name has Stop using and the note about the only member", () => {
    const w = mountNet([site({ used: true })], [{ node: PEER_FULL, name: WIKI }]);
    const row = rowOf(w);
    expect(row.get("button").text()).toBe("Stop using");
    expect(row.text()).toContain("Mesh Town opens it only through this member. If the member is offline, the site does not open.");
    mounted.wrapper.unmount();
    expect(rowOf(mountNet([site()])).text()).not.toContain("only through this member");
  });

  it("is also shown in the phone app", () => {
    Object.defineProperty(navigator, "userAgent", { value: APP_AGENT, configurable: true });
    const w = mountNet([site()]);
    expect(w.find("#sites-own-tbody").exists()).toBe(false);
    expect(rowOf(w).get("button").text()).toBe("Use");
  });

  it("a name that looks like markup is shown as text", () => {
    const w = mountNet([site({ name: "<b>x</b>", node_name: "<i>m</i>" })]);
    expect(w.find("#sites-net-tbody b").exists()).toBe(false);
    expect(w.find("#sites-net-tbody i").exists()).toBe(false);
    expect(w.get("#sites-net-tbody").text()).toContain("<b>x</b>");
  });
});

describe("Use", () => {
  it("use_asks_first: no request before the answer, Cancel sends nothing", async () => {
    const w = mountNet([site()]);
    await clickUse(w);
    await flushPromises();
    expect(document.querySelector("#member-confirm-yes")).not.toBeNull();
    expect(api).not.toHaveBeenCalled();
    await answer("#member-confirm-cancel");
    expect(api).not.toHaveBeenCalled();
    expect(rowOf(w).find("[data-site-note]").exists()).toBe(false);
  });

  it("confirm_names_site_and_member: the question has the name and the member, and no line about replacing", async () => {
    const w = mountNet([site()]);
    await clickUse(w);
    await flushPromises();
    expect(document.querySelector("#confirm-title").textContent).toBe("Use wiki.corp.example?");
    expect(dialogText()).toContain("All programs that use Mesh Town on this device will open wiki.corp.example through peer-one. Continue only if you expect this site from this member.");
    expect(dialogText()).not.toContain("This replaces");
    expect(document.querySelector("#member-confirm-yes").textContent).toBe("Use");
    await answer("#member-confirm-cancel");
  });

  it("yes writes the pair into used_sites only, and the row says to restart the browser", async () => {
    const w = mountNet([site()], [{ node: PEER_FULL, name: DOCS }]);
    await clickUse(w);
    await answer("#member-confirm-yes");
    expect(api).toHaveBeenCalledTimes(1);
    const put = api.mock.calls[0][2].config.ports;
    expect(put.used_sites).toEqual([{ node: PEER_FULL, name: DOCS }, { node: PEER_FULL, name: WIKI }]);
    expect(put.sites).toEqual([]);
    await nextRows([site({ used: true })]);
    expect(rowOf(w).get("[data-site-note]").text()).toBe("If the browser does not open this site, restart the browser.");
  });

  it("use_replaces_same_name_of_other_host: the question says who is replaced; the old pair goes, the other names stay", async () => {
    const other = site({ node: PEER2_FULL, node_name: "peer-two", used: true });
    const w = mountNet([site(), other, site({ name: DOCS, used: true })], [{ node: PEER2_FULL, name: WIKI }, { node: PEER2_FULL, name: DOCS }]);
    await clickUse(w);
    await flushPromises();
    expect(dialogText()).toContain("This replaces peer-two.");
    await answer("#member-confirm-yes");
    expect(usedPut()).toEqual([{ node: PEER2_FULL, name: DOCS }, { node: PEER_FULL, name: WIKI }]);
  });

  it("the note about the browser goes when another member replaces the row", async () => {
    const w = mountNet([site()]);
    await clickUse(w);
    await answer("#member-confirm-yes");
    await nextRows([site({ used: true })]);
    expect(rowOf(w).find("[data-site-note]").exists()).toBe(true);
    await nextRows([site(), site({ node: PEER2_FULL, node_name: "peer-two", used: true })]);
    expect(rowOf(w).find("[data-site-note]").exists()).toBe(false);
  });

  it("a refusal of the node stays at the row and the note does not appear", async () => {
    const w = mountNet([site()]);
    api.mockRejectedValue(new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.used_sites", message: "site \"wiki.corp.example\" is already used in network \"friends\"" }] }));
    await clickUse(w);
    await answer("#member-confirm-yes");
    expect(rowOf(w).get("[data-site-error]").text()).toBe("site \"wiki.corp.example\" is already used in network \"friends\"");
    await nextRows([site({ used: true })]);
    expect(rowOf(w).find("[data-site-note]").exists()).toBe(false);
  });
});

describe("Stop using", () => {
  it("stop_using_removes_only_that_name: the same name at another member and other names stay", async () => {
    const used = [{ node: PEER_FULL, name: WIKI }, { node: PEER_FULL, name: DOCS }, { node: PEER2_FULL, name: WIKI }];
    const w = mountNet([site({ used: true }), site({ name: DOCS, used: true })], used);
    await clickStop(w);
    await flushPromises();
    expect(usedPut()).toEqual([{ node: PEER_FULL, name: DOCS }, { node: PEER2_FULL, name: WIKI }]);
    expect(document.querySelector("#member-confirm-yes")).toBeNull();
  });

  it("gone_record_keeps_stop_using: the row stays with its text and only the button Stop using", async () => {
    const w = mountNet([site({ shared: false, used: true, ports: [] })], [{ node: PEER_FULL, name: WIKI }]);
    const row = rowOf(w);
    expect(row.text()).toContain("The member does not share this site with you now.");
    expect(row.findAll("button").map((b) => b.text())).toEqual(["Stop using"]);
    expect(row.text()).not.toContain("Mesh Town opens it only through this member");
    await clickStop(w);
    await flushPromises();
    expect(usedPut()).toEqual([]);
  });
});

describe("the last refusal", () => {
  it("each_refusal_has_its_text", () => {
    const texts = {
      offline: "the member was offline",
      not_opened: "the member did not let you open this port",
      no_service: "the site did not answer the member",
      timed_out: "no answer in time",
      failed: "the connection failed",
    };
    for (const [reason, text] of Object.entries(texts)) {
      const w = mountNet([site({ used: true, last_error: reason })]);
      expect(rowOf(w).get("[data-site-reason]").text()).toBe("Last try: " + text);
      mounted.wrapper.unmount();
    }
    const quiet = mountNet([site({ last_error: null })]);
    expect(rowOf(quiet).find("[data-site-reason]").exists()).toBe(false);
  });
});
