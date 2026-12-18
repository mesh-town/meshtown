/* The invite in the address (`invite-param.ts`). */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { hasManyInvites, inviteFromMessage, inviteFromSearch, withoutInvite } from "./invite-param.ts";

describe("inviteFromSearch", () => {
  it("takes an invite", () => {
    assert.equal(inviteFromSearch("?token=a&invite=mesh-invite2-abc%20def"), "mesh-invite2-abc def");
  });
  it("takes an upper-case invite as lower case", () => {
    assert.equal(inviteFromSearch("?invite=MESH-INVITE2-ABC"), "mesh-invite2-abc");
  });
  it("ignores other values and a missing parameter", () => {
    assert.equal(inviteFromSearch("?invite=hello"), "");
    assert.equal(inviteFromSearch("?token=a"), "");
    assert.equal(inviteFromSearch(""), "");
  });
});

describe("withoutInvite", () => {
  it("keeps the other parameters and the hash", () => {
    assert.equal(withoutInvite("?token=a&invite=mesh-invite2-x", "/", "#home"), "/?token=a#home");
  });
  it("drops the question mark when nothing is left", () => {
    assert.equal(withoutInvite("?invite=mesh-invite2-x", "/", ""), "/");
  });
});

describe("an invite inside a pasted message", () => {
  const message = (invite) => "Join my group.\n1. Install: https://example.org\n3. Paste this invite:\n" + invite + "\nThe invite works once.";
  const last = (invite) => "Join my group.\nThe invite works once.\n3. Paste this invite:\n" + invite;
  it("finds the invite inside a pasted message", () => {
    assert.equal(inviteFromMessage(message("mesh-invite2-abc")), inviteFromMessage("  mesh-invite2-abc "));
    assert.equal(inviteFromMessage(message("MESH-INVITE2-ABC")), "mesh-invite2-abc");
    assert.equal(inviteFromMessage(last("mesh-invite2-abc")), "mesh-invite2-abc");
  });
  it("two different invites in one message are refused", () => {
    const two = message("mesh-invite2-abc") + "\n" + message("mesh-invite2-xyz");
    assert.equal(hasManyInvites(two), true);
    assert.equal(hasManyInvites(message("mesh-invite2-abc") + " mesh-invite2-abc"), false);
    assert.equal(inviteFromMessage(two), two.trim());
  });
  it("leaves a word key alone", () => {
    assert.equal(inviteFromMessage(" word word word "), "word word word");
  });
});
