/* The member row: the main facts stay in the row; number, version and traffic sit in a closed "Details". */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { baseState, PEER_FULL } from "../testing/section.mjs";
import PeerRow from "./PeerRow.vue";

const peer = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", country: "DE", version: "0.0.1", online: true, path: "direct", rtt_ms: 30, self: false, exit: true, overloaded: null, through_peer_bytes: 1500 };

const rowOf = (over) => mount(PeerRow, { props: { peer: { ...peer, ...over }, state: baseState(), chosen: [], member: null } });

describe("PeerRow details", () => {
  it("details", () => {
    const w = rowOf({});
    const details = w.get("details.peer-details");
    expect(details.get("summary").text()).toBe("Details");
    expect(details.attributes("open")).toBeUndefined();
    expect(details.get(".peer-code").text()).toBe("bbbb2222");
    expect(details.get(".peer-version").text()).toBe("0.0.1");
    expect(details.get(".peer-traffic").text()).toBe("Your traffic: 1.5 KB");
    const outside = w.html().replace(details.html(), "");
    expect(outside).toContain("peer-one");
    expect(w.get(".peer-country").text()).toBe("DE");
    expect(w.get(".peer-meta").text()).toBe("online · 30 ms");
    expect(w.get("[data-exit-via]").text()).toBe("Use as exit");
    expect(w.findAll(".peer-code, .peer-version, .peer-traffic").every((e) => details.element.contains(e.element))).toBe(true);
    expect(w.find(".peer-older").exists()).toBe(true);
  });

  it("without number, version and traffic there is no Details", () => {
    const w = rowOf({ id: "", version: null, through_peer_bytes: 0 });
    expect(w.find("details").exists()).toBe(false);
  });
});
