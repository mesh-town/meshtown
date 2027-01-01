/* Token exchange from the address before mounting: a computer page keeps no token; the phone app keeps a permanent one. */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { getToken } from "../core/token.ts";
import { defaultShellDeps } from "../shell/shell-deps.ts";
import { adoptAndExchangeToken } from "./token-exchange.ts";

const APP_UA = "Mozilla/5.0 MeshTownApp/Android";

function stubExchange(status, body) {
  const fetch = vi.fn(async () => new Response(JSON.stringify(body), { status }));
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

const ANSWERS = [
  ["token", () => stubExchange(200, { via: "token" })],
  ["temp", () => stubExchange(200, { via: "temp" })],
  ["404 (old node)", () => stubExchange(404, { error: "not_found" })],
  ["429", () => stubExchange(429, { error: "too_many" })],
  ["network error", () => vi.stubGlobal("fetch", async () => { throw new TypeError("Failed to fetch"); })],
];

beforeEach(() => {
  sessionStorage.clear();
  history.replaceState(null, "", "/?token=abc123#peers");
});

describe("adoptAndExchangeToken", () => {
  it("POST /api/auth/token with the token, the address is cleaned", async () => {
    const fetch = stubExchange(200, { via: "temp" });
    await adoptAndExchangeToken(defaultShellDeps);
    expect(fetch.mock.calls[0][0]).toBe("/api/auth/token");
    expect(JSON.parse(fetch.mock.calls[0][1].body)).toEqual({ token: "abc123" });
    expect(location.href).not.toContain("token=");
    expect(location.hash).toBe("#peers");
  });

  it.each(ANSWERS)("computer: no token in storage — answer %s", async (_, answer) => {
    answer();
    await adoptAndExchangeToken(defaultShellDeps);
    expect(getToken()).toBe("");
    expect(location.href).not.toContain("token=");
  });

  it("computer: an old stored token is removed, with or without a token in the address", async () => {
    history.replaceState(null, "", "/");
    sessionStorage.setItem("meshtown.token", "old");
    const fetch = stubExchange(200, { via: "temp" });
    await adoptAndExchangeToken(defaultShellDeps);
    expect(fetch).not.toHaveBeenCalled();
    expect(getToken()).toBe("");
  });

  it.each([["token", "abc123"], ["temp", ""]])("phone app: as before — via %s", async (via, stored) => {
    vi.spyOn(navigator, "userAgent", "get").mockReturnValue(APP_UA);
    stubExchange(200, { via });
    await adoptAndExchangeToken(defaultShellDeps);
    expect(getToken()).toBe(stored);
  });

  it("phone app: as before — a failed exchange keeps the token, no token keeps the stored one", async () => {
    vi.spyOn(navigator, "userAgent", "get").mockReturnValue(APP_UA);
    stubExchange(404, { error: "not_found" });
    await adoptAndExchangeToken(defaultShellDeps);
    expect(getToken()).toBe("abc123");
    history.replaceState(null, "", "/");
    await adoptAndExchangeToken(defaultShellDeps);
    expect(getToken()).toBe("abc123");
  });
});
