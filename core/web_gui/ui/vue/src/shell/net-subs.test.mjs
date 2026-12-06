/* `net-subs.ts`: the three sections inside a network tab and how the address hash picks one. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { netSubViews, peersSub, pickNetSub } from "./net-subs.ts";

const NET_B = "k7q2xa";

describe("netSubViews", () => {
  describe("on a computer", () => {
    it("three sections in order: Members, Shared ports, This computer", () => {
      assert.deepEqual(netSubViews(false), [
        { id: "members", label: "Members" },
        { id: "services", label: "Shared ports" },
        { id: "device", label: "This computer" },
      ]);
    });
  });

  describe("in the phone app", () => {
    it("has the services section and keeps members and device", () => {
      const ids = netSubViews(true).map((s) => s.id);
      assert.ok(ids.includes("services"), "services is shown");
      assert.ok(ids.includes("members"), "members stays");
      assert.ok(ids.includes("device"), "device stays");
    });

    it("three sections: Members, Shared ports and This phone", () => {
      assert.deepEqual(netSubViews(true), [
        { id: "members", label: "Members" },
        { id: "services", label: "Shared ports" },
        { id: "device", label: "This phone" },
      ]);
    });
  });
});

describe("peersSub", () => {
  describe("the hash names a section after the net", () => {
    it("services", () => assert.equal(peersSub(`#peers/${NET_B}/services`), "services"));
    it("device", () => assert.equal(peersSub("#peers/main/device"), "device"));
    it("members", () => assert.equal(peersSub(`#peers/${NET_B}/members`), "members"));
  });

  describe("no section in the hash", () => {
    it("a net without a tail — members", () => assert.equal(peersSub("#peers/main"), "members"));
    it("the bare #peers — members", () => assert.equal(peersSub("#peers"), "members"));
    it("add — members", () => assert.equal(peersSub("#peers/add"), "members"));
    it("an empty or missing hash — members", () => {
      assert.equal(peersSub(""), "members", "empty");
      assert.equal(peersSub(null), "members", "null");
      assert.equal(peersSub(undefined), "members", "undefined");
    });
  });

  describe("a hash that is not a section", () => {
    it("an unknown section after the net — members", () => {
      assert.equal(peersSub(`#peers/${NET_B}/bogus`), "members");
    });

    it("another top-level section — members", () => {
      assert.equal(peersSub("#log"), "members");
      assert.equal(peersSub("#home/services"), "members");
    });
  });

  describe("the removed #ports link", () => {
    it("#ports — members", () => {
      assert.equal(peersSub("#ports"), "members");
    });
  });
});

describe("pickNetSub", () => {
  describe("on a computer", () => {
    it("keeps every wanted section", () => {
      for (const sub of ["members", "services", "device"]) assert.equal(pickNetSub(sub, false), sub, sub);
    });
  });

  describe("in the phone app", () => {
    it("services is kept", () => {
      assert.equal(pickNetSub("services", true), "services");
    });

    it("members and device are kept", () => {
      assert.equal(pickNetSub("members", true), "members");
      assert.equal(pickNetSub("device", true), "device");
    });
  });
});
