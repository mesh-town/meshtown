/* "Phones" card: the town access switch shows the saved state after a refused change. */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { STORE_KEY } from "../core/store.ts";
import { getPhones, setPhoneMember } from "./phones-api.ts";
import PhonesCard from "./PhonesCard.vue";

vi.mock("./phones-api.ts", async (orig) => ({ ...(await orig()), getPhones: vi.fn(), setPhoneMember: vi.fn() }));

const store = { config: { shadowsocks: { enabled: true }, socks: { enabled: true } } };
const phone = (member) => [{ name: "a", created_at: 1, member }];

async function mountCard() {
  getPhones.mockResolvedValue(phone(true));
  const w = mount(PhonesCard, { global: { provide: { [STORE_KEY]: store } } });
  await flushPromises();
  return w;
}

beforeEach(() => vi.resetAllMocks());

describe("PhonesCard town access", () => {
  it("phones_member_toggle_shows_saved_state_after_failure", async () => {
    const w = await mountCard();
    expect(w.get(".phone-member-toggle").element.checked).toBe(true);
    setPhoneMember.mockRejectedValue({ code: "key_file", message: "x" });
    await w.get(".phone-member-toggle").setValue(false);
    await flushPromises();
    expect(setPhoneMember).toHaveBeenCalledWith(expect.anything(), "a", false);
    expect(w.get(".phone-member-toggle").element.checked).toBe(true);
    expect(w.find("#phones-error").exists()).toBe(true);
    setPhoneMember.mockResolvedValue(undefined);
    getPhones.mockResolvedValue(phone(false));
    await w.get(".phone-member-toggle").setValue(false);
    await flushPromises();
    expect(w.get(".phone-member-toggle").element.checked).toBe(false);
    expect(w.find("#phones-error").exists()).toBe(false);
  });
});
