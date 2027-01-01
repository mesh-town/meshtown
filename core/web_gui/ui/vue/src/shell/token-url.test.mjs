/* `token-url.ts`: the token from the page address. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { takeTokenFromUrl } from "./token-url.ts";

describe("takeTokenFromUrl", () => {
  it("token removed, path and hash preserved", () => {
    const got = takeTokenFromUrl("http://127.0.0.1:7070/?token=abc#peers");
    assert.deepEqual(got, { token: "abc", cleanUrl: "/#peers" });
  });

  it("other parameters stay", () => {
    const got = takeTokenFromUrl("http://h/p?a=1&token=abc&b=2#log");
    assert.equal(got.token, "abc");
    assert.equal(got.cleanUrl, "/p?a=1&b=2#log");
  });

  it("no token — null", () => {
    assert.equal(takeTokenFromUrl("http://h/?a=1#log"), null);
  });
});
