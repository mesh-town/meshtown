/* The member row: hints that a phone cannot show on hover stand as visible text. */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { baseState, OLD_VERSION, OWN_VERSION, PEER_FULL, SELF_FULL } from "../testing/section.mjs";
import { memberRow } from "../testing/members-fixtures.mjs";
import PeerRow from "./PeerRow.vue";

const peer = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", version: OLD_VERSION, online: true, self: false, through_peer_bytes: 1500 };
const mountRow = (over = {}, member = null) => mount(PeerRow, { props: { peer: { ...peer, ...over }, state: baseState(), chosen: [], member } });

describe("PeerRow hints", () => {
  it("says what to do about an older version, in visible text", () => {
    expect(mountRow().get(".peer-older").text()).toBe("older version — ask them to update");
  });

  it("puts a space before the invited-as note", () => {
    const member = memberRow({ id_full: PEER_FULL, name: "peer-one", invited_as: "Anna" });
    const w = mountRow({}, member);
    expect(w.get(".peer-who").text()).toContain('older version — ask them to update (invited as "Anna")');
  });

  it("shows the full id of the own row inside Details", () => {
    const w = mountRow({ self: true, id: "aaaa1111", id_full: SELF_FULL, version: OWN_VERSION });
    const full = w.get("details.peer-details .peer-id-full");
    expect(full.text()).toBe(SELF_FULL);
    expect(full.classes()).toContain("mono");
    expect(mountRow().find(".peer-id-full").exists()).toBe(false);
  });

  it("explains the traffic inside Details", () => {
    const hint = mountRow().get("details.peer-details .peer-traffic-hint");
    expect(hint.text()).toContain("Last 7 days.");
    expect(hint.classes()).toContain("hint");
  });
});
