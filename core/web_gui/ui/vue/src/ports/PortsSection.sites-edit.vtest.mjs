/* "Sites I share": the editor, "Stop sharing", the phone app and the busy flag shared with the ports. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api, ApiError } from "../core/api.ts";
import { baseConfig, baseState, mountSection, PEER_FULL } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const APP = { port: 80, name: "luci", for: "all" };
const WIKI = { name: "wiki.corp.example", ports: [443, 80], for: "all" };
const DOCS = { name: "docs.corp.example", ports: [443], for: [PEER_FULL] };
const USED = { node: PEER_FULL, name: "other.example" };
const APP_AGENT = "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android";
let mounted;

afterEach(() => {
  mounted.wrapper.unmount();
  api.mockReset();
  Reflect.deleteProperty(navigator, "userAgent");
});

function mountSites() {
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
  const sites = [WIKI, DOCS];
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: baseState({ ports: { published: [], network: [], own_sites: sites.map((s) => ({ name: s.name, ports: s.ports, state: "ok" })), network_sites: [] } }),
    config: baseConfig({ ports: { published: [APP], devices: [], sites, used_sites: [USED], opened: [] } }),
  });
  return mounted.wrapper;
}

const lastPorts = () => api.mock.calls.at(-1)[2].config.ports;
const editBtn = (name) => `[data-site-edit="${name}"]`;

async function openEditor(w, name) {
  await w.get(editBtn(name)).trigger("click");
}

describe("the editor", () => {
  it("opens under its row with the ports and the audience of the entry, and has no name field", async () => {
    const w = mountSites();
    await openEditor(w, DOCS.name);
    expect(w.get(".port-edit h3").text()).toBe("Edit site docs.corp.example");
    expect(w.get(`[data-site-edit-ports="${DOCS.name}"]`).element.value).toBe("443");
    expect(w.get("#site-edit-docs\\.corp\\.example-audience-nodes").element.checked).toBe(true);
    expect(w.findAll(".port-edit input[type=text]")).toHaveLength(1);
  });

  it("edit_changes_ports_and_audience_only: the name, the other entries and the other lists stay", async () => {
    const w = mountSites();
    await openEditor(w, WIKI.name);
    await w.get(`[data-site-edit-ports="${WIKI.name}"]`).setValue("8443, 8080");
    await w.get("#site-edit-wiki\\.corp\\.example-audience-nodes").setValue();
    await w.get('.port-edit [data-port-audience-node="' + PEER_FULL + '"]').setValue(true);
    await w.get("[data-site-edit-save]").trigger("click");
    await flushPromises();
    const ports = lastPorts();
    expect(ports.sites).toEqual([{ name: WIKI.name, ports: [8443, 8080], for: [PEER_FULL] }, DOCS]);
    expect(ports.published).toEqual([APP]);
    expect(ports.used_sites).toEqual([USED]);
    expect(w.find(".port-edit").exists()).toBe(false);
    expect(w.get("#sites-status").text()).toBe("Saved");
  });

  it("bad ports and an empty choice of members show the error in the editor and send nothing", async () => {
    const w = mountSites();
    await openEditor(w, WIKI.name);
    await w.get(`[data-site-edit-ports="${WIKI.name}"]`).setValue("0");
    await w.get("[data-site-edit-save]").trigger("click");
    await flushPromises();
    expect(w.get(".port-edit .field-error-text").text()).toBe("Write 1 to 16 ports, each from 1 to 65535, for example 443, 80.");
    await w.get(`[data-site-edit-ports="${WIKI.name}"]`).setValue("443");
    await w.get("#site-edit-wiki\\.corp\\.example-audience-nodes").setValue();
    await w.get("[data-site-edit-save]").trigger("click");
    await flushPromises();
    expect(w.get(".port-edit .field-error-text").text()).toBe("Choose who can open the site.");
    expect(api).not.toHaveBeenCalled();
  });

  it("the refusal of the node stays in the editor, and Cancel closes it without a request", async () => {
    const w = mountSites();
    await openEditor(w, WIKI.name);
    api.mockRejectedValue(new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.sites", message: "too many ports" }] }));
    await w.get("[data-site-edit-save]").trigger("click");
    await flushPromises();
    expect(w.get(".port-edit .field-error-text").text()).toBe("too many ports");
    api.mockClear();
    await w.get("[data-site-edit-cancel]").trigger("click");
    expect(w.find(".port-edit").exists()).toBe(false);
    expect(api).not.toHaveBeenCalled();
  });
});

describe("stop sharing", () => {
  it("stop_sharing_removes_only_that_name", async () => {
    const w = mountSites();
    await w.get(`[data-site-stop="${WIKI.name}"]`).trigger("click");
    await flushPromises();
    const ports = lastPorts();
    expect(ports.sites).toEqual([DOCS]);
    expect(ports.published).toEqual([APP]);
    expect(ports.used_sites).toEqual([USED]);
    expect(w.get("#sites-status").text()).toBe("Saved");
  });

  it("a refusal of the node shows in the status line of the card", async () => {
    const w = mountSites();
    api.mockRejectedValue(new ApiError(500, "failed", "The node did not save the list."));
    await w.get(`[data-site-stop="${WIKI.name}"]`).trigger("click");
    await flushPromises();
    expect(w.get("#sites-status").text()).not.toBe("");
    expect(w.get("#sites-status").classes()).toContain("field-error-text");
  });
});

describe("the phone app", () => {
  it("host_form_hidden_in_app_page: no card, no form, no buttons of the host", () => {
    Object.defineProperty(navigator, "userAgent", { value: APP_AGENT, configurable: true });
    const w = mountSites();
    expect(w.find("#sites-own-tbody").exists()).toBe(false);
    expect(w.find("#site-add-btn").exists()).toBe(false);
    expect(w.find("[data-site-edit]").exists()).toBe(false);
    expect(w.text()).not.toContain("Sites I share");
    expect(w.get("table[aria-label='Sites shared with you']").exists()).toBe(true);
  });
});

describe("one busy flag", () => {
  it("ports_and_sites_share_one_busy_flag: while a port saves, a site does not start, and the other way round", async () => {
    const w = mountSites();
    let release = () => {};
    api.mockImplementation(() => new Promise((resolve) => { release = () => resolve({ config: {}, rev: 3 }); }));
    await w.get("#port-add-port").setValue("9090");
    await w.get("#port-add-btn").trigger("click");
    expect(w.get("#site-add-btn").attributes("disabled")).toBeDefined();
    await w.get("#site-add-name").setValue("a.example");
    await w.get("#site-add-audience-all").setValue();
    await w.get("#site-add-btn").trigger("click");
    await w.get(`[data-site-stop="${WIKI.name}"]`).trigger("click");
    expect(api).toHaveBeenCalledTimes(1);
    release();
    await flushPromises();
    await w.get(`[data-site-stop="${WIKI.name}"]`).trigger("click");
    expect(api).toHaveBeenCalledTimes(2);
    expect(w.get("#port-add-btn").attributes("disabled")).toBeDefined();
    release();
    await flushPromises();
  });
});
