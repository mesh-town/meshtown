/* The leave dialog of the Members tab (`useMembersActions`): only the town creator reads that nobody takes this place.
 * The text itself is checked in `dialog-specs.test.mjs`. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { acceptOverview, parseOverview } from "../core/overview.ts";
import { createStore } from "../core/store.ts";
import { createFakeNode } from "../testing/fake-node.mjs";
import { ANNA_FULL, ME_FULL, managedNode, managedMembers, managedState } from "../testing/managed-fixtures.mjs";
import { NET_A, NET_B, twoNets } from "../testing/overview-fixtures.mjs";
import { leaveCreatorLine } from "./members-managed-texts.ts";
import { useMembersActions } from "./use-members-actions.ts";

describe("the leave dialog in one town", () => {
  it("the creator, with another admin: the last paragraph is about the creator", async () => {
    const spec = await leaveSpec(managedNode());
    assert.equal(spec.title, 'Leave the town "work"?');
    assert.equal(spec.body.length, 2);
    assert.equal(spec.body.at(-1), leaveCreatorLine());
  });

  it("an admin who is not the creator: no such paragraph", async () => {
    const spec = await leaveSpec(managedNode({ admins: [ANNA_FULL, ME_FULL] }));
    assert.equal(spec.title, 'Leave the town "work"?');
    assert.equal(spec.body.length, 1);
  });

  it("a regular member: no such paragraph", async () => {
    const spec = await leaveSpec(managedNode({ meRole: "member", admins: [ANNA_FULL] }));
    assert.equal(spec.body.length, 1);
  });

  it("the creator who is the only admin gets the dialog of the only admin", async () => {
    const spec = await leaveSpec(managedNode({ admins: [ME_FULL] }));
    assert.equal(spec.title, 'You\'re the only admin of "work"');
    assert.ok(!spec.body.includes(leaveCreatorLine()));
  });
});

describe("the leave dialog in two towns", () => {
  it.each([
    ["the town this computer created", NET_A, true],
    ["the other town", NET_B, false],
  ])("%s", async (_name, slot, creator) => {
    const spec = await leaveSpec(oneTownCreated(), slot);
    assert.equal(spec.body.includes(leaveCreatorLine()), creator, spec.body.join(" | "));
  });

  it("the same when the created town is not the main one", async () => {
    const spec = await leaveSpec(oneTownCreated([ANNA_FULL, ME_FULL], [ME_FULL, ANNA_FULL]), NET_B);
    assert.equal(spec.body.at(-1), leaveCreatorLine());
  });
});

// ---------------------------------------------------------------- setup

/** A node with two towns; the first id of each admin list is the creator. */
function oneTownCreated(adminsA = [ME_FULL, ANNA_FULL], adminsB = [ANNA_FULL, ME_FULL]) {
  const [stateA, stateB] = [managedState({ admins: adminsA }), managedState({ admins: adminsB })];
  const options = twoNets({ state: stateB, members: managedMembers(stateB) });
  options.state = stateA;
  options.slots[0].members = managedMembers(stateA);
  return createFakeNode(options);
}

/** The dialog that "Leave town…" opens in the tab of `slot`; the answer is "cancel". */
async function leaveSpec(node, slot = NET_A) {
  const store = createStore();
  const reply = await node.fetch("/api/overview", { method: "GET" });
  acceptOverview(store, parseOverview(await reply.json()));
  const actions = useMembersActions(store, () => slot, { api: async () => assert.fail("no request is expected"), busTarget: new EventTarget() });
  const asked = [];
  actions.dialog.value = { ask: async (spec) => (asked.push(spec), false) };
  await actions.pick("leave", ME_FULL);
  assert.equal(asked.length, 1);
  return asked[0];
}
