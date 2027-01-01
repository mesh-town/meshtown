/* The desktop window asks the tray for a link: the request line, who asks, and the "signed out" mark. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { defineComponent } from "vue";
import { defaultShellDeps } from "../shell/shell-deps.ts";
import { authStatus, exchangeToken, logout } from "./login-api.ts";
import PasswordRow from "./PasswordRow.vue";
import { adoptAndExchangeToken } from "./token-exchange.ts";
import { useAuth } from "./use-auth.ts";
import { askWindow, markSignedOut } from "./window-sign-in.ts";

vi.mock("./login-api.ts", async (orig) => ({ ...(await orig()), authStatus: vi.fn(), exchangeToken: vi.fn(), logout: vi.fn() }));

const WINDOW_UA = "Mozilla/5.0 MeshTownApp/Desktop";
const MARK = "meshtown.signed-out";
let post;

beforeEach(() => {
  vi.resetAllMocks();
  post = vi.fn();
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(WINDOW_UA);
  vi.stubGlobal("ipc", { postMessage: post });
  authStatus.mockResolvedValue({ password_set: true, access: "localnet", listening: "localnet", via: "password" });
});
afterEach(() => {
  sessionStorage.clear();
  history.replaceState(null, "", "/");
});

const askAt = (hash) => {
  history.replaceState(null, "", "/" + hash);
  expect(askWindow()).toBe(true);
  return post.mock.calls.at(-1)[0];
};

async function signOut() {
  const row = mount(PasswordRow);
  await flushPromises();
  await row.get("#logout-btn").trigger("click");
  await flushPromises();
  row.unmount();
}

describe("the request line", () => {
  it("carries the page section", () => {
    expect(askAt("#peers/main")).toBe("signin #peers/main");
    expect(askAt("#" + "a".repeat(64))).toBe("signin #" + "a".repeat(64));
  });

  it.each(["", "#", "#" + "a".repeat(65), "#a?b", "#a%20b", "#a.b"])("section %j — exactly \"signin\"", (hash) => {
    expect(askAt(hash)).toBe("signin");
  });

  it("a browser and a window without ipc do not ask", () => {
    vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 Chrome/1");
    expect(askWindow()).toBe(false);
    vi.spyOn(navigator, "userAgent", "get").mockReturnValue(WINDOW_UA);
    vi.stubGlobal("ipc", undefined);
    expect(askWindow()).toBe(false);
    expect(post).not.toHaveBeenCalled();
  });
});

describe("the signed-out mark", () => {
  it("is set before the logout request; after sign out the window does not ask", async () => {
    let atRequest = null;
    logout.mockImplementation(async () => { atRequest = sessionStorage.getItem(MARK); });
    await signOut();
    expect(atRequest).not.toBeNull();
    expect(askWindow()).toBe(false);
  });

  it("a failed sign out leaves no mark", async () => {
    logout.mockRejectedValue(new Error("down"));
    await signOut();
    expect(sessionStorage.getItem(MARK)).toBeNull();
    expect(askWindow()).toBe(true);
  });

  it("a token in the address removes the mark", async () => {
    markSignedOut();
    history.replaceState(null, "", "/?token=abc");
    exchangeToken.mockResolvedValue({ via: "token" });
    await adoptAndExchangeToken(defaultShellDeps);
    expect(askWindow()).toBe(true);
  });

  it("a password sign-in removes the mark", () => {
    markSignedOut();
    let auth;
    const host = mount(defineComponent({ setup() { auth = useAuth({ awaitingToken: false }); return () => null; } }));
    auth.loggedIn();
    expect(askWindow()).toBe(true);
    host.unmount();
  });
});
