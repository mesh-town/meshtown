/* The removal dialog names the invites that still work; a failed read does not block the removal. */

import { describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { ApiError } from "../core/api.ts";
import { createStore } from "../core/store.ts";
import { useMembersActions } from "./use-members-actions.ts";
import { openInvitesLine, inviteOf } from "./invites-texts.ts";
import { AT_UNIX, invitesReply, membersReply, openInvite } from "../testing/members-fixtures.mjs";
import { PEER_FULL } from "../testing/section.mjs";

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
