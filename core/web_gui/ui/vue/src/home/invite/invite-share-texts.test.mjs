/* The message of the "Copy" button and the invite inside it (`invite-share-texts.ts`). */

import { afterEach, describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { inviteFromMessage } from "../join/invite-param.ts";
import { INVITE_SHARE_AS_QR, INVITE_SHARE_AS_TEXT, INVITE_SHARE_COPY, INVITE_SHARE_COPY_BARE, INVITE_SHARE_SEND, INVITE_SHARE_SCAN, inviteShareMessage, inviteShareScan } from "./invite-share-texts.ts";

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

describe("inviteShareScan", () => {
  afterEach(() => vi.unstubAllGlobals());
  it("the phone app says \"In the phone app\"; a desktop keeps the Android line", () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (iPhone) MeshTownApp/iOS" });
    assert.equal(inviteShareScan(), "In the phone app, tap “Scan QR”. Point the camera here.");
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Macintosh) Chrome/126.0 Safari/537.36" });
    assert.equal(inviteShareScan(), INVITE_SHARE_SCAN);
    assert.ok(INVITE_SHARE_SCAN.startsWith("On Android"));
  });
});

describe("button texts", () => {
  it("the view switch and the copy buttons say what they do", () => {
    assert.equal(INVITE_SHARE_AS_TEXT, "Text");
    assert.equal(INVITE_SHARE_AS_QR, "QR code");
    assert.equal(INVITE_SHARE_COPY, "Copy with instructions");
    assert.equal(INVITE_SHARE_COPY_BARE, "Copy invite");
    assert.equal(INVITE_SHARE_SEND, "Share invite…");
  });
});
