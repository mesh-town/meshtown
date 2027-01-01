/* "Revoke" in "Pending invites": the question first, then the call; the answer belongs to the town that asked. The API
 * is a stub of `api()`, the dialog is a stub of the `ask` property. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { ApiError, api } from "../core/api.ts";
import { invitesReply, openInvite } from "../testing/members-fixtures.mjs";
import PendingInvites from "./PendingInvites.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const MINE = openInvite();
const OTHER = openInvite({ hash: "b".repeat(64), for_whom: null, mine: false, issuer_name: "anna" });
const LAPTOP = openInvite({ hash: "c".repeat(64), for_whom: "Pete" });
let wrapper;
let ask;

const deferred = () => {
  let resolve;
  const promise = new Promise((r) => { resolve = r; });
  return { promise, resolve };
};
const open = async () => {
  wrapper = mount(PendingInvites, { props: { slot: "main", meAdmin: true, ask } });
  await flushPromises();
};
const row = (i) => wrapper.find(`[data-invite="${i.hash}"]`);
const press = async (i) => {
  await row(i).get('[data-act="revoke"]').trigger("click");
  await flushPromises();
};
const posts = () => api.mock.calls.filter((c) => c[0] === "POST");

beforeEach(() => {
  api.mockReset();
  api.mockResolvedValue(invitesReply([MINE, OTHER, LAPTOP]));
  ask = vi.fn(async () => true);
});
afterEach(() => wrapper.unmount());

describe("PendingInvites: revoke", () => {
  it("every row has a button with its own name, mine and another admin's", async () => {
    await open();
    expect(row(MINE).get('[data-act="revoke"]').attributes("aria-label")).toBe('Revoke the invite for "Anna"');
    expect(row(OTHER).get('[data-act="revoke"]').attributes("aria-label")).toBe("Revoke this invite");
  });

  it("asks first; a refusal in the dialog sends nothing", async () => {
    ask = vi.fn(async () => false);
    await open();
    await press(MINE);
    expect(ask).toHaveBeenCalledWith({
      title: 'Revoke the invite for "Anna"?',
      body: ["Nobody can join with this invite any more. To invite this person later, make a new invite."],
      action: "Revoke",
      danger: true,
    });
    expect(posts()).toEqual([]);
  });

  it("the title of an invite without a label", async () => {
    await open();
    await press(OTHER);
    expect(ask.mock.calls[0][0].title).toBe("Revoke this invite?");
  });

  it("posts the hash and shows the list of the answer", async () => {
    await open();
    api.mockResolvedValueOnce(invitesReply([MINE, LAPTOP]));
    await press(OTHER);
    expect(posts()).toEqual([["POST", "/api/network/invites/revoke", { hash: OTHER.hash }]]);
    expect(row(OTHER).exists()).toBe(false);
    expect(row(MINE).exists()).toBe(true);
  });

  it("a refusal is shown at the row", async () => {
    await open();
    api.mockRejectedValueOnce(new ApiError(409, "busy", "x"));
    await press(MINE);
    expect(row(MINE).get('[role="alert"]').text()).toBe("The town is starting, try again in a moment.");
  });

  it("not_found reads the list again", async () => {
    await open();
    api.mockRejectedValueOnce(new ApiError(404, "not_found", "x"));
    api.mockResolvedValueOnce(invitesReply([OTHER]));
    await press(MINE);
    expect(row(MINE).exists()).toBe(false);
    expect(row(OTHER).exists()).toBe(true);
  });

  it("the town changes while the dialog is open: the call goes to the old one, the new list stays", async () => {
    const answer = deferred();
    ask = vi.fn(() => answer.promise);
    await open();
    await press(MINE);
    api.mockResolvedValueOnce(invitesReply([LAPTOP]));
    await wrapper.setProps({ slot: "ab2c3d" });
    await flushPromises();
    api.mockResolvedValueOnce(invitesReply([OTHER]));
    answer.resolve(true);
    await flushPromises();
    expect(posts()).toEqual([["POST", "/api/network/invites/revoke", { hash: MINE.hash }]]);
    expect(wrapper.findAll("[data-invite]").map((r) => r.attributes("data-invite"))).toEqual([LAPTOP.hash]);
  });

  it("a late read does not bring the revoked row back", async () => {
    await open();
    const late = deferred();
    api.mockReturnValueOnce(late.promise);
    await wrapper.setProps({ refreshKey: "2" });
    api.mockResolvedValueOnce(invitesReply([OTHER, LAPTOP]));
    await press(MINE);
    late.resolve(invitesReply([MINE, OTHER, LAPTOP]));
    await flushPromises();
    expect(row(MINE).exists()).toBe(false);
  });

  it("keeps the unsaved label of another invite", async () => {
    await open();
    await row(LAPTOP).get("input").setValue("Pete, phone");
    api.mockResolvedValueOnce(invitesReply([OTHER, LAPTOP]));
    await press(MINE);
    expect(row(LAPTOP).get("input").element.value).toBe("Pete, phone");
  });
});
