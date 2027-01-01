/* The removal dialog names the invites that still work; a failed read does not block the removal.
 * During the read the person can choose another action: then the removal dialog does not open. */

import { describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { ApiError } from "../core/api.ts";
import { createStore } from "../core/store.ts";
import { useMembersActions } from "./use-members-actions.ts";
import { openInvitesLine, inviteOf } from "./invites-texts.ts";
import { AT_UNIX, invitesReply, membersReply, openInvite } from "../testing/members-fixtures.mjs";
import { PEER2_FULL, PEER_FULL } from "../testing/section.mjs";

const named = (...names) => names.map((for_whom) => openInvite({ for_whom }));

async function shown(action, read) {
  const store = createStore();
  store.members = membersReply();
  const api = vi.fn(read);
  const actions = useMembersActions(store, () => store.lead, { api });
  let spec;
  actions.dialog.value = { ask: async (s) => { spec = s; return false; } };
  await actions.pick(action, PEER_FULL);
  return { spec, api };
}

describe("the removal dialog and the open invites", () => {
  it("names them", async () => {
    const { spec, api } = await shown("exclude", async () => invitesReply(named("Anna, laptop", "Pete")));
    assert.deepEqual(api.mock.calls, [["GET", "/api/network/invites"]]);
    assert.equal(
      spec.body.at(-1),
      'Pending invites still work: "Anna, laptop", "Pete". peer-one can come back with one of them. Revoke the ones peer-one may have in "Pending invites".',
    );
  });

  it("stays as before without invites or when the read fails", async () => {
    const none = await shown("exclude", async () => invitesReply([]));
    const failed = await shown("exclude", async () => { throw new ApiError(409, "busy"); });
    assert.equal(none.spec.body.length, 1);
    assert.deepEqual(failed.spec.body, none.spec.body);
    assert.equal(failed.spec.action, "Remove");
  });

  it("a block does not read the invites", async () => {
    const { spec, api } = await shown("block", async () => invitesReply(named("Anna")));
    assert.equal(api.mock.calls.length, 0);
    assert.ok(spec);
  });
});

// The page during a slow read of the invites: each read waits for `answer(n)`; the dialogs stay open.
function slowPage() {
  const store = createStore();
  store.members = membersReply();
  const waiting = [];
  const at = { slot: store.lead };
  const api = vi.fn(() => new Promise((resolve) => waiting.push(resolve)));
  const actions = useMembersActions(store, () => at.slot, { api });
  const titles = [];
  actions.dialog.value = { ask: (spec) => { titles.push(spec.title); return new Promise(() => {}); } };
  const answer = async (n) => {
    waiting[n](invitesReply([]));
    await new Promise((done) => setTimeout(done));
  };
  return { actions, at, titles, answer };
}

describe("another choice during the read of the invites", () => {
  it("an action on another member: only its dialog opens", async () => {
    const { actions, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    void actions.pick("block", PEER2_FULL);
    await answer(0);
    assert.equal(titles.length, 1);
    assert.match(titles[0], /^Block /);
  });

  it("an action without a dialog also cancels the removal", async () => {
    const { actions, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    void actions.pick("unblock", PEER2_FULL);
    await answer(0);
    assert.deepEqual(titles, []);
  });

  it("a question of another part of the page: only that question opens", async () => {
    const { actions, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    void actions.confirm({ title: "Revoke?", body: [], action: "Revoke", danger: true });
    await answer(0);
    assert.deepEqual(titles, ["Revoke?"]);
  });

  it("the same removal twice: one dialog", async () => {
    const { actions, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    void actions.pick("exclude", PEER_FULL);
    await answer(0);
    await answer(1);
    assert.equal(titles.length, 1);
  });

  it("another town: no dialog", async () => {
    const { actions, at, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    at.slot = "other";
    await answer(0);
    assert.deepEqual(titles, []);
  });

  it("without another choice the dialog opens after the read", async () => {
    const { actions, titles, answer } = slowPage();
    void actions.pick("exclude", PEER_FULL);
    await answer(0);
    assert.equal(titles.length, 1);
  });
});

describe("openInvitesLine", () => {
  it("one invite", () => {
    assert.equal(
      openInvitesLine("Max", named("Anna")),
      'One pending invite still works: "Anna". Max can come back with it. If Max may have it, revoke it in "Pending invites".',
    );
  });

  it("three invites are all named, five are cut after three", () => {
    assert.match(openInvitesLine("Max", named("a", "b", "c")), /: "a", "b", "c"\. Max/);
    assert.match(openInvitesLine("Max", named("a", "b", "c", "d", "e")), /: "a", "b", "c" and 2 more\. Max/);
  });

  it("an invite without a label is named by its date, without quotes", () => {
    assert.ok(openInvitesLine("Max", named(null)).includes(`works: ${inviteOf(AT_UNIX)}. Max`));
  });

  it("no invites — no line", () => {
    assert.equal(openInvitesLine("Max", []), null);
  });
});
