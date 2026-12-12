/* The state dot of a member row: the exit and its clients carry two different colours and a tooltip. */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { baseState, PEER_FULL } from "../testing/section.mjs";
import PeerRow from "./PeerRow.vue";

const peer = { id: "bbbb2222", id_full: PEER_FULL, name: "peer-one", online: true, self: false, exit: true, overloaded: null };
const stateWith = (clients) => ({ ...baseState(), exit: { ...baseState().exit, clients } });
const rowOf = (chosen, clients) => mount(PeerRow, { props: { peer, state: stateWith(clients), chosen } });

describe("PeerRow exit colour", () => {
  it("exit row carries the exit colour and its title", () => {
    const dot = rowOf([PEER_FULL], []).get(".dot");
    expect(dot.classes()).toContain("dot-exit");
    expect(dot.attributes("title")).toBe("Your exit");
  });

  it("client row carries the client colour, not the exit colour, and its title", () => {
    const dot = rowOf([], [PEER_FULL]).get(".dot");
    expect(dot.classes()).toContain("dot-client");
    expect(dot.classes()).not.toContain("dot-exit");
    expect(dot.attributes("title")).toBe("Uses your exit");
  });

  it("plain row stays green without a title", () => {
    const dot = rowOf([], []).get(".dot");
    expect(dot.classes()).toContain("dot-green");
    expect(dot.attributes("title")).toBeUndefined();
  });
});
