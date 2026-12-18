/* The message of the "Copy" button and the invite inside it (`invite-share-texts.ts`). */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { inviteFromMessage } from "../join/invite-param.ts";
import { inviteShareMessage } from "./invite-share-texts.ts";

const INSTALL = "https://example.org/install";
const INVITE = "mesh-invite2-abcdef";

describe("inviteShareMessage", () => {
  it("share message names the install address and the invite", () => {
    const text = inviteShareMessage(INSTALL, INVITE);
    assert.ok(text.includes(INSTALL));
    assert.ok(text.split("\n").includes(INVITE));
    assert.ok(text.includes("valid for 24 hours"));
    assert.equal(text.split("\n").at(-1), INVITE);
  });
  it("copy invite only gives the bare invite", () => {
    assert.equal(inviteFromMessage(inviteShareMessage(INSTALL, INVITE)), INVITE);
    assert.equal(inviteFromMessage(INVITE), INVITE);
  });
});
