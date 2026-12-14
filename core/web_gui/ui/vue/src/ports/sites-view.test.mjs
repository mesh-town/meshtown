/* Site names: the cleaning of a name, the ports of the form and the edits of the list `ports.sites`. */

import { describe, expect, it } from "vitest";
import { cleanSiteName, ownSiteItems, parseSitePorts, siteStateText, sitesAfterAdd, sitesAfterEdit, sitesAfterRemove } from "./sites-view.ts";

const WIKI = { name: "wiki.corp.example", ports: [443, 80], for: "all" };
const DOCS = { name: "docs.corp.example", ports: [443], for: ["B".repeat(64)] };

describe("the name", () => {
  it("is cleaned like the node does: spaces, upper case, one dot at the end", () => {
    expect(cleanSiteName("  Wiki.Corp.Example. ")).toBe("wiki.corp.example");
    expect(cleanSiteName("a..")).toBe("a.");
    expect(cleanSiteName(null)).toBe("");
  });
});

describe("the ports of the form", () => {
  it("bad_ports_show_error: empty, zero, too big, too many, not a number", () => {
    expect(parseSitePorts("")).toBeNull();
    expect(parseSitePorts(" , ")).toBeNull();
    expect(parseSitePorts("0")).toBeNull();
    expect(parseSitePorts("65536")).toBeNull();
    expect(parseSitePorts("443, abc")).toBeNull();
    expect(parseSitePorts("80.5")).toBeNull();
    expect(parseSitePorts("-1")).toBeNull();
    expect(parseSitePorts(Array.from({ length: 17 }, (_, i) => i + 1).join(","))).toBeNull();
  });

  it("takes a comma or a space between ports, drops a repeat and keeps the order", () => {
    expect(parseSitePorts("443, 80")).toEqual([443, 80]);
    expect(parseSitePorts("443 80,443  8080")).toEqual([443, 80, 8080]);
    expect(parseSitePorts(" 1,65535 ")).toEqual([1, 65535]);
  });

  it("16 ports pass; 16 different numbers written 17 times pass too", () => {
    expect(parseSitePorts(Array.from({ length: 16 }, (_, i) => i + 1).join(","))).toHaveLength(16);
    expect(parseSitePorts("1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1")).toEqual([1]);
  });
});

describe("share", () => {
  it("share_needs_audience: no choice and an empty list of members are the same error", () => {
    const text = "Choose who can open the site.";
    expect(sitesAfterAdd([], { name: "a.example", ports: "443", audience: null }).error).toBe(text);
    expect(sitesAfterAdd([], { name: "a.example", ports: "443", audience: [] }).error).toBe(text);
  });

  it("appends the cleaned name with its ports and audience; the list is not changed", () => {
    const list = [WIKI];
    const res = sitesAfterAdd(list, { name: " Docs.Corp.Example. ", ports: "443 443", audience: ["B".repeat(64)] });
    expect(res.changes).toEqual({ "ports.sites": [WIKI, DOCS] });
    expect(list).toEqual([WIKI]);
  });

  it("taken_name_shows_error: a name in the list is refused, also in another spelling", () => {
    expect(sitesAfterAdd([WIKI], { name: "WIKI.corp.example.", ports: "443", audience: "all" }).error).toBe("Site wiki.corp.example is already shared.");
  });

  it("an empty name is an error", () => {
    expect(sitesAfterAdd([], { name: "  ", ports: "443", audience: "all" }).error).toBe("Write the name of the site.");
  });

  it("the first fault in the order of the form: name, ports, audience", () => {
    expect(sitesAfterAdd([], { name: "", ports: "x", audience: null }).error).toBe("Write the name of the site.");
    expect(sitesAfterAdd([], { name: "a", ports: "x", audience: null }).error).toBe("Write 1 to 16 ports, each from 1 to 65535, for example 443, 80.");
  });
});

describe("edit and remove", () => {
  it("edit_changes_ports_and_audience_only: the name and the other entries stay, the order stays", () => {
    const res = sitesAfterEdit([WIKI, DOCS], { name: "wiki.corp.example", ports: "8443", audience: ["C".repeat(64)] });
    expect(res.changes).toEqual({ "ports.sites": [{ name: "wiki.corp.example", ports: [8443], for: ["C".repeat(64)] }, DOCS] });
  });

  it("a name that is not in the list is an error", () => {
    expect(sitesAfterEdit([WIKI], { name: "gone.example", ports: "443", audience: "all" }).error).toBe("Site gone.example is not shared.");
  });

  it("the edit checks the ports and the audience too", () => {
    expect(sitesAfterEdit([WIKI], { name: WIKI.name, ports: "0", audience: "all" }).error).toContain("1 to 16 ports");
    expect(sitesAfterEdit([WIKI], { name: WIKI.name, ports: "443", audience: [] }).error).toBe("Choose who can open the site.");
  });

  it("stop_sharing_removes_only_that_name", () => {
    expect(sitesAfterRemove([WIKI, DOCS], WIKI.name)).toEqual({ "ports.sites": [DOCS] });
  });
});

describe("the rows", () => {
  it("each_site_state_has_its_text, and an unknown state reads as not checked", () => {
    expect(siteStateText("ok")).toBe("the site answered");
    expect(siteStateText("no_answer")).toBe("the site did not answer");
    expect(siteStateText("unknown")).toBe("not checked yet");
    expect(siteStateText("closed_address")).toBe("The name leads to an address that cannot be shared. Turn off VPN mode on this computer to share this site.");
    expect(siteStateText("something_new")).toBe("not checked yet");
  });

  it("the audience of a row comes from the entry of the same name; no state rows — no items", () => {
    const rows = [{ name: WIKI.name, ports: [443, 80], state: "ok" }];
    expect(ownSiteItems(rows, [WIKI], []).map((i) => i.audience)).toEqual(["all members"]);
    expect(ownSiteItems(undefined, [WIKI], [])).toEqual([]);
  });
});
