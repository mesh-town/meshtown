/* The header tail of a town with one member and no address directory: it says what is true, not what is wrong. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { othersOnlineText } from "./status-line.ts";

const SELF = { id: "me", id_full: "me_full", self: true, online: true };

describe("othersOnlineText > lone town", () => {
  it("lone town says no other members yet", () => {
    const state = { peers: [SELF], transport: { dht: { joined: false } }, node: { uptime_sec: 300 } };
    assert.equal(othersOnlineText(state), "no other members yet");
  });

  it("a town that is still loading says Loading…", () => {
    const state = { peers: [SELF], transport: { dht: { joined: false } }, node: { uptime_sec: 10 } };
    assert.equal(othersOnlineText(state), "Loading…");
  });
});
