/* The `log.readers` setting → the choice on the page. */

import { describe, expect, it } from "vitest";
import { baseState, PEER2_FULL, PEER_FULL } from "../testing/section.mjs";
import { choiceOf } from "./log-readers.ts";

const peers = baseState().peers;
const GONE = "D".repeat(64);

describe("choiceOf", () => {
  it.each([["no key", undefined], ["null", null]])("%s: off", (_, readers) => {
    expect(choiceOf(readers, peers, [PEER_FULL])).toEqual({ on: false, mode: "nodes", selected: [] });
  });

  it("[]: on, nobody", () => {
    expect(choiceOf([], peers, [PEER_FULL])).toEqual({ on: true, mode: "nodes", selected: [] });
  });

  it("all: on, keeps the earlier marks", () => {
    expect(choiceOf("all", peers, [PEER_FULL])).toEqual({ on: true, mode: "all", selected: [PEER_FULL] });
  });

  it("a list: marks in the order of the members, a member that left stays", () => {
    expect(choiceOf([GONE, PEER2_FULL, PEER_FULL], peers, [])).toEqual({ on: true, mode: "nodes", selected: [PEER_FULL, PEER2_FULL, GONE] });
  });
});
