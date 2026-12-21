/* The tab row: `work` with `3 online` (the tab's `sub`; the word "managed" is in the header, not the tab). A tab whose network has a deletion notice (same `id_hex`) shows `deleted` instead of the online count. */

import { describe, expect, it } from "vitest";
import { MAIN, setup } from "../core/overview-test-support.mjs";
import { membersReply, selfRow } from "../testing/members-fixtures.mjs";
import { netTabs } from "./net-tabs-view.ts";

const NOTICE = { id: 3, kind: "net_deleted", label: "work", id_hex: "9c0100", by: "b".repeat(64), by_name: "anna", at_unix: 1792400000 };

describe("a tab", () => {
  it("says the online count only", () => {
    const tab = tabOf({ peers_online: 3, peers_total: 4 });
    expect(tab.sub).toBe("3 online");
  });

  it("with nobody online says 0 online", () => {
    const tab = tabOf({ peers_online: 0, peers_total: 0 });
    expect(tab.sub).toBe("0 online");
  });

  it("with no connection keeps the no-connection text", () => {
    expect(tabOf({ peers_online: 0, peers_total: 2 }).sub).toBe("no connection");
  });
});

describe("the tab of a node without a town", () => {
  it("says No town yet, with no count", () => {
    const tab = tabOf({ label: null, id_hex: null, peers_online: 0, peers_total: 0 });
    expect(tab.name).toBe("No town yet");
    expect(tab.sub).toBe("");
  });
});

describe("a tab with a deletion notice of the same network", () => {
  it("says deleted instead of the online count", () => {
    const tab = tabOf({ peers_online: 3, peers_total: 4 }, [NOTICE]);
    expect(tab.sub).toBe("deleted");
  });

  it("a notice of another network changes nothing", () => {
    const tab = tabOf({ peers_online: 3, peers_total: 4 }, [{ ...NOTICE, id_hex: "other" }]);
    expect(tab.sub).toBe("3 online");
  });
});

describe("a broken slot", () => {
  it("a broken slot says can't start", () => {
    const { store } = setup([{ id: MAIN }, { id: "k7q2xa", brief: { id_hex: null, label: null, status: "broken", peers_online: 0, peers_total: 0 }, state: null }]);
    const tab = netTabs(store).find((t) => t.slot === "k7q2xa");
    expect(tab.sub).toBe("can't start");
    expect(tab.title).toBe(`${tab.name} — can't start: its saved settings can't be read`);
  });

  it("refused still wins over broken", () => {
    const { store } = setup([{ id: MAIN }, { id: "k7q2xa", brief: { id_hex: null, status: "broken" }, state: { node: { invite_join: { state: "refused" } } } }]);
    const tab = netTabs(store).find((t) => t.slot === "k7q2xa");
    expect(tab.sub).toBe("not accepted");
  });
});

function tabOf(brief, notices = [], members = null) {
  const { store } = setup([{ id: MAIN, brief: { label: "work", id_hex: "9c0100", ...brief } }]);
  store.notices = notices;
  store.members = members;
  return netTabs(store)[0];
}
