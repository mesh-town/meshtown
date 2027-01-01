/* The Members tab of a Managed town, the whole page on a fake node: the Admin badge, the line of admins (`#admins-line`),
 * the plaque instead of the invite button (`#peers-invite-note`), the "Delete town for everyone…" entry (`#you-delete-net-btn`
 * in the "You" block, which shows with several towns) and the card of an excluded computer with the admin's name.
 * Town "work" is the single one unless a test says two; names: this computer "finch-unwary", admins "anna" and (when listed) "bob". */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { INVITE_NAME, openInviteDialog, submitInviteDialog } from "../testing/invite-dialog.mjs";
import { visibleText } from "../testing/dom.mjs";
import { createFakeNode } from "../testing/fake-node.mjs";
import { ANNA_FULL, BOB_FULL, ID_HEX, ME_FULL, NET_NAME, managedMembers, managedNode, managedState, nodeConfig, serveManaged } from "../testing/managed-fixtures.mjs";
import { excludedInfo, invitesReply, memberRow, membersReply, openInvite } from "../testing/members-fixtures.mjs";
import { NET_B, twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, polls, settle, unmountPage } from "../testing/page.mjs";

beforeEach(() => localStorage.clear());
afterEach(() => unmountPage());

describe("the Admin badge", () => {
  it("is on every admin row in a Managed town, this computer's own row included", async () => {
    const page = await open(managedNode({ meRole: "admin", admins: [ME_FULL, ANNA_FULL] }));
    expect(page.badgesOf("finch-unwary")).toContain("Admin");
    expect(page.badgesOf("anna")).toContain("Admin");
  });

  it("is not on a plain member", async () => {
    const page = await open(managedNode({ meRole: "admin", admins: [ME_FULL, ANNA_FULL] }));
    expect(page.badgesOf("bob")).not.toContain("Admin");
  });

  it("a member computer sees it on the admins' rows only", async () => {
    const page = await open(managedNode({ meRole: "member", admins: [ANNA_FULL] }));
    expect(page.badgesOf("anna")).toContain("Admin");
    expect(page.badgesOf("finch-unwary")).not.toContain("Admin");
  });

});

describe("the line of admins", () => {
  it("names this computer you and the others by name", async () => {
    const page = await open(managedNode({ meRole: "admin", admins: [ME_FULL, ANNA_FULL] }));
    expect(page.adminsLine()).toBe("Admins: you, anna");
  });

  it("a member computer sees the names only", async () => {
    const page = await open(managedNode({ meRole: "member", admins: [ANNA_FULL, BOB_FULL] }));
    expect(page.adminsLine()).toBe("Admins: anna, bob");
  });
});

describe("the invitation", () => {
  describe("a member of a Managed town", () => {
    it("sees the plaque with the admins, without the button", async () => {
      const page = await open(managedNode({ meRole: "member", admins: [ANNA_FULL, BOB_FULL] }));
      expect(page.inviteNote()).toBe('Only admins can invite people to "work". Ask anna or bob to send an invite.');
      expect(page.inviteButton().exists()).toBe(false);
    });

    it("one admin makes it Ask <a> to send an invite.", async () => {
      const page = await open(managedNode({ meRole: "member", admins: [ANNA_FULL] }));
      expect(page.inviteNote()).toBe('Only admins can invite people to "work". Ask anna to send an invite.');
    });

    it("an admin with no name goes by the short id", async () => {
      const page = await open(managedNode({ meRole: "member", admins: [ANNA_FULL, "d3d3d3d3" + "0".repeat(56)] }));
      expect(page.inviteNote()).toContain("d3d3d3d3");
    });
  });

  describe("an admin", () => {
    it("keeps the button and has no plaque", async () => {
      const page = await open(managedNode({ meRole: "admin" }));
      expect(page.inviteButton().exists()).toBe(true);
      expect(page.wrapper.find("#peers-invite-note").exists()).toBe(false);
    });

    it("shows a newly issued invite immediately with its name and timestamp", async () => {
      const node = managedNode({ meRole: "admin" });
      const invite = openInvite({ for_whom: "Guest laptop" });
      node.routes["POST /api/network/invite"] = () => {
        node.routes["GET /api/network/invites"] = invitesReply([invite]);
        return { invite: "mesh-invite2-example" };
      };
      const { wrapper } = await open(node);
      expect(wrapper.get("#pending-invites-empty").text()).toBe("No pending invites");
      const dialog = await openInviteDialog(wrapper, "#peers-invite-btn");
      await dialog.get(INVITE_NAME).setValue(invite.for_whom);
      await submitInviteDialog(dialog);
      await settle();

      const row = wrapper.get(`[data-invite="${invite.hash}"]`);
      expect(row.get("input").element.value).toBe(invite.for_whom);
      expect(row.get("time").attributes("datetime")).toBe(new Date(invite.made_unix * 1000).toISOString());
    });

    it("a member who joined by invite: the list is read again", async () => {
      const node = managedNode({ meRole: "admin" });
      const invite = openInvite({ for_whom: "Bob's phone" });
      node.routes["GET /api/network/invites"] = invitesReply([invite]);
      const { wrapper } = await open(node);
      expect(wrapper.find(`[data-invite="${invite.hash}"]`).exists()).toBe(true);

      node.routes["GET /api/network/invites"] = invitesReply([]);
      const { members } = node;
      const joined = memberRow({ id: "eeee5555", id_full: "e".repeat(64), name: "Bob's phone" });
      node.routes["GET /api/members"] = membersReply({ rows: [...members.members, joined], admins: members.admins, me_admin: true });
      await polls(node, 1);
      expect(wrapper.find(`[data-invite="${invite.hash}"]`).exists()).toBe(false);
      expect(wrapper.get("#pending-invites-empty").text()).toBe("No pending invites");
    });
  });
});

describe("deleting the town", () => {
  describe("an admin with several towns", () => {
    it("sees the red entry in the You block", async () => {
      const page = await openTwoManaged({ meRole: "admin" });
      expect(page.deleteButton().text()).toBe("Delete town for everyone…");
      expect(page.deleteButton().classes()).toContain("btn-danger");
    });

    it("the entry opens a dialog that asks for the name", async () => {
      const page = await openTwoManaged({ meRole: "admin" });
      await page.whenDeleteClicked();
      expect(page.wrapper.find("#member-reason").exists(), "the typed-name field").toBe(true);
      expect(page.wrapper.get("#member-confirm-yes").attributes("disabled"), "not before the name is typed").toBeDefined();
    });

    it("confirming sends the delete with confirm:true to this town", async () => {
      const page = await openTwoManaged({ meRole: "admin" });
      await page.whenDeleteConfirmed();
      const sent = page.node.calls.filter((c) => c.method === "POST" && c.path.endsWith("/network/delete"));
      expect(sent).toHaveLength(1);
      expect(sent[0].body).toEqual({ confirm: true });
      expect(sent[0].path).toContain(NET_B);
    });
  });

  describe("after the deletion", () => {
    it("the admin reads that the town is gone and dismisses it with OK", async () => {
      const page = await openTwoManaged({ meRole: "admin" });
      await page.whenDeleteConfirmed();
      expect(page.wrapper.get("#deleted-net-banner").text()).toContain('You deleted "work". Each member leaves the town when their Mesh Town receives the deletion.');
      await page.wrapper.get("#deleted-net-ok").trigger("click");
      expect(page.wrapper.find("#deleted-net-banner").exists()).toBe(false);
    });
  });

  describe("delete row", () => {
    it("admin: leave and delete sit in different blocks, a note under delete", async () => {
      const page = await openTwoManaged({ meRole: "admin" });
      const del = page.wrapper.get("#you-delete-block");
      expect(del.find("#you-leave").exists()).toBe(false);
      expect(del.find("#you-delete-net-btn").exists()).toBe(true);
      expect(page.wrapper.get("#you-leave").element.closest("#you-delete-block")).toBeNull();
      expect(del.get("#you-delete-note").text()).toBe("Only admins can do this. You can't undo it.");
    });

    it("member: no button and no note", async () => {
      const page = await openTwoManaged({ meRole: "member", admins: [ANNA_FULL] });
      expect(page.wrapper.find("#you-delete-net-btn").exists()).toBe(false);
      expect(page.wrapper.find("#you-delete-note").exists()).toBe(false);
    });
  });

  describe("a member", () => {
    it("has no entry", async () => {
      const page = await openTwoManaged({ meRole: "member", admins: [ANNA_FULL] });
      expect(page.wrapper.find("#you-delete-net-btn").exists()).toBe(false);
    });
  });
});

describe("a computer excluded by an admin", () => {
  it("is told who removed it and how to come back", async () => {
    const page = await open(excludedNode({ excluded_by: { id: ANNA_FULL, name: "anna" } }));
    expect(page.pageText()).toContain('An admin (anna) removed this computer from "work". To come back, ask an admin for a new invite.');
  });

  it("a bare id string names the admin as well", async () => {
    const page = await open(excludedNode({ excluded_by: "b1b1b1b1" }));
    expect(page.pageText()).toContain("An admin (b1b1b1b1) removed this computer");
  });

  it("passes `excluded_reason` to the card", async () => {
    const page = await open(excludedNode({ excluded_by: "b1b1b1b1", excluded_reason: "spam" }));
    expect(page.pageText()).toContain("Reason: spam");
  });

  it("without excluded_by keeps the old text", async () => {
    const page = await open(excludedNode({}));
    expect(page.pageText()).not.toContain("An admin (");
  });
});

function excludedNode(network) {
  const state = managedState({ meRole: "member", admins: [ANNA_FULL], network });
  state.members = { count: 1, gossip_neighbors: 0, me_excluded: true };
  const members = managedMembers(state);
  members.me_excluded = true;
  members.members = members.members.map((m) => (m.self ? memberRow({ ...m, status: "excluded", excluded: excludedInfo() }) : m));
  const node = createFakeNode({ state, config: nodeConfig(), slots: [{ id: "main", label: NET_NAME, id_hex: ID_HEX, members }] });
  serveManaged(node, { brief: { me_admin: false, can_invite: false, me_excluded: true } });
  return node;
}

// A node with the plain first town and the Managed "work" as the second one.
function openTwoManaged({ meRole, admins }) {
  const state = managedState({ meRole, admins, network: { id_hex: "net-bbbb" } });
  const opts = twoNets({ label: NET_NAME, state, members: managedMembers(state), id_hex: "net-bbbb" });
  const node = createFakeNode({ ...opts, config: nodeConfig() });
  serveManaged(node, { briefs: { [NET_B]: { me_admin: meRole === "admin", can_invite: meRole === "admin" } } });
  node.routes["POST /api/network/delete"] = {};
  node.slotList.filter((s) => s !== node).forEach((s) => (s.routes["POST /api/network/delete"] = {}));
  return open(node, "peers/" + NET_B + "/device");
}

async function open(node, hash = "peers") {
  const { wrapper, store } = await mountPage(node, { hash });
  const section = () => wrapper.get("#sec-peers");
  const rowOf = (name) => wrapper.findAll("#peers-list > *").find((r) => r.text().includes(name));
  const click = async (w) => { await w.trigger("click"); await settle(); };
  return {
    node, wrapper, store,
    pageText: () => visibleText(section().element).replace(/\s+/g, " "),
    listText: () => wrapper.get("#peers-list").text(),
    badgesOf: (name) => (rowOf(name) ? rowOf(name).findAll(".peer-badge").map((b) => b.text()) : ["<no such row: " + name + ">"]),
    adminsLine: () => wrapper.get("#admins-line").text().replace(/\s+/g, " ").trim(),
    inviteNote: () => wrapper.get("#peers-invite-note").text().replace(/\s+/g, " ").trim(),
    inviteButton: () => wrapper.find("#peers-invite-btn"),
    deleteButton: () => wrapper.get("#you-delete-net-btn"),
    whenDeleteClicked: () => click(wrapper.get("#you-delete-net-btn")),
    async whenDeleteConfirmed() {
      await click(wrapper.get("#you-delete-net-btn"));
      await wrapper.get("#member-reason").setValue(NET_NAME);
      await settle();
      await click(wrapper.get("#member-confirm-yes"));
    },
  };
}

vi.setConfig({ testTimeout: 15000 });
