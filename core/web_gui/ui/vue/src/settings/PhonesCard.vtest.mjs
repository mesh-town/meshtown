// Component tests of the card for phone keys.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { ApiError, api } from "../core/api.ts";
import { baseConfig, mountSection } from "../testing/section.mjs";
import PhonesCard from "./PhonesCard.vue";
import { PHONES_KEY_FILE, PHONES_NO_ADDRESS, PHONES_OFF, PHONES_REMOVED, PHONES_SOCKS_OFF } from "./phones-texts.ts";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const SVG = '<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>';
const on = (extra = {}) => baseConfig({ shadowsocks: { enabled: true, port: 8388, endpoint: "a.example:8388" }, socks: { enabled: true }, ...extra });
let list;
let reply;

beforeEach(() => {
  list = [{ name: "alice", created_at: 1 }];
  reply = { name: "bob", link: "ss://secret", qr: SVG };
  api.mockReset();
  api.mockImplementation(async (method, path) => {
    if (method === "GET") return { keys: list };
    if (method === "DELETE") return { removed: true };
    return reply;
  });
});

async function mountCard(config = on()) {
  const m = mountSection(PhonesCard, { config });
  await flushPromises();
  return m;
}

describe("PhonesCard", () => {
  it("off_shows_turn_on_line", async () => {
    const { wrapper } = await mountCard(baseConfig({ shadowsocks: { enabled: false } }));
    expect(wrapper.text()).toContain(PHONES_OFF);
    expect(api).not.toHaveBeenCalled();
  });

  it("lists_phone_names_as_text", async () => {
    list = [{ name: "<b>x</b>", created_at: 1 }];
    const { wrapper } = await mountCard();
    expect(wrapper.get(".phone-name").text()).toBe("<b>x</b>");
    expect(wrapper.find(".phone-name b").exists()).toBe(false);
  });

  it("add_opens_dialog_with_qr_img", async () => {
    const { wrapper } = await mountCard();
    await wrapper.get("#phones-name").setValue("bob");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(api).toHaveBeenCalledWith("POST", "/api/shadowsocks/keys", { name: "bob" });
    const img = wrapper.get("#phones-qr");
    expect(img.element.tagName).toBe("IMG");
    expect(img.attributes("src")).toMatch(/^data:image\/svg\+xml/);
    expect(wrapper.find("#phones-dialog svg").exists()).toBe(false);
  });

  it("null_link_shows_address_hint", async () => {
    reply = { name: "bob", link: null, qr: null };
    const { wrapper } = await mountCard();
    await wrapper.get("#phones-name").setValue("bob");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(wrapper.text()).toContain(PHONES_NO_ADDRESS);
    expect(wrapper.find("#phones-qr").exists()).toBe(false);
  });

  it("closing_dialog_forgets_link", async () => {
    const { wrapper } = await mountCard();
    await wrapper.get(".phone-show").trigger("click");
    await flushPromises();
    expect(api).toHaveBeenCalledWith("POST", "/api/shadowsocks/keys/link", { name: "alice" });
    expect(wrapper.find("#phones-qr").exists()).toBe(true);
    await wrapper.get("#phones-close").trigger("click");
    await flushPromises();
    expect(wrapper.find("#phones-qr").exists()).toBe(false);
    expect(wrapper.html()).not.toContain("secret");
    expect(wrapper.html()).not.toContain("svg+xml");
  });

  it("remove_shows_half_minute_line", async () => {
    const { wrapper } = await mountCard();
    await wrapper.get(".phone-remove").trigger("click");
    await flushPromises();
    expect(api).toHaveBeenCalledWith("DELETE", "/api/shadowsocks/keys", { name: "alice" });
    expect(wrapper.text()).toContain(PHONES_REMOVED);
  });

  it("broken_file_keeps_card", async () => {
    api.mockRejectedValue(new ApiError(500, "key_file", "bad"));
    const { wrapper } = await mountCard();
    expect(wrapper.text()).toContain(PHONES_KEY_FILE);
    expect(wrapper.find("#phones-name").exists()).toBe(true);
    expect(wrapper.find("#phones-list").exists()).toBe(false);
  });

  it("socks_off_shows_warning", async () => {
    const { wrapper } = await mountCard(on({ socks: { enabled: false } }));
    expect(wrapper.text()).toContain(PHONES_SOCKS_OFF);
  });
  it("phones_member_toggle_shows_saved_state_after_failure", async () => {
    list = [{ name: "a", created_at: 1, member: true }];
    let refuse = true;
    api.mockImplementation(async (method, path) => {
      if (method === "GET") return { keys: list };
      if (path !== "/api/shadowsocks/keys/member") return reply;
      if (refuse) throw new ApiError(500, "key_file", "bad");
      return { name: "a", member: false };
    });
    const { wrapper } = await mountCard();
    expect(wrapper.get(".phone-member-toggle").element.checked).toBe(true);
    await wrapper.get(".phone-member-toggle").setValue(false);
    await flushPromises();
    expect(api).toHaveBeenCalledWith("POST", "/api/shadowsocks/keys/member", { name: "a", member: false });
    expect(wrapper.get(".phone-member-toggle").element.checked).toBe(true);
    expect(wrapper.find("#phones-error").exists()).toBe(true);
    refuse = false;
    list = [{ name: "a", created_at: 1, member: false }];
    await wrapper.get(".phone-member-toggle").setValue(false);
    await flushPromises();
    expect(wrapper.get(".phone-member-toggle").element.checked).toBe(false);
    expect(wrapper.find("#phones-error").exists()).toBe(false);
  });
});
