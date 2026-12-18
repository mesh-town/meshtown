// Tests of the requests of the phone keys API.
import { describe, expect, it, vi } from "vitest";
import { addPhone, getPhones, phoneErrorText, phoneLink, removePhone, setPhoneMember } from "./phones-api.ts";
import { PHONES_KEY_FILE } from "./phones-texts.ts";

describe("phones api", () => {
  it("calls_use_process_paths", async () => {
    const api = vi.fn(async () => ({ keys: [{ name: "a", created_at: 5 }], name: "a", link: "ss://x", qr: "<svg/>" }));
    expect(await getPhones(api)).toEqual([{ name: "a", created_at: 5, member: false }]);
    expect(api).toHaveBeenLastCalledWith("GET", "/api/shadowsocks");
    expect(await addPhone(api, "a")).toEqual({ name: "a", link: "ss://x", qr: "<svg/>" });
    expect(api).toHaveBeenLastCalledWith("POST", "/api/shadowsocks/keys", { name: "a" });
    await phoneLink(api, "a");
    expect(api).toHaveBeenLastCalledWith("POST", "/api/shadowsocks/keys/link", { name: "a" });
    await removePhone(api, "a");
    expect(api).toHaveBeenLastCalledWith("DELETE", "/api/shadowsocks/keys", { name: "a" });
  });

  it("set_member_posts_name_and_flag", async () => {
    const api = vi.fn(async () => ({ keys: [{ name: "a", created_at: 5, member: true }, { name: "b", created_at: 6 }] }));
    await setPhoneMember(api, "a", true);
    expect(api).toHaveBeenLastCalledWith("POST", "/api/shadowsocks/keys/member", { name: "a", member: true });
    await setPhoneMember(api, "a", false);
    expect(api).toHaveBeenLastCalledWith("POST", "/api/shadowsocks/keys/member", { name: "a", member: false });
    expect(await getPhones(api)).toEqual([{ name: "a", created_at: 5, member: true }, { name: "b", created_at: 6, member: false }]);
  });

  it("null link stays null", async () => {
    const api = vi.fn(async () => ({ name: "a", link: null, qr: null }));
    expect(await addPhone(api, "a")).toEqual({ name: "a", link: null, qr: null });
  });

  it("error_codes_have_sentences", () => {
    for (const code of ["name_used", "key_limit", "no_key", "no_storage", "key_file", "bad_request"]) {
      const text = phoneErrorText({ code, message: "raw" });
      expect(text).not.toContain("raw");
      expect(text.endsWith(".")).toBe(true);
    }
    expect(phoneErrorText({ code: "key_file" })).toBe(PHONES_KEY_FILE);
    expect(phoneErrorText({ code: "other", message: "boom" })).toContain("boom");
  });
});
