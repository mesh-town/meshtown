/* The head of the Towns tab on a narrow screen, the whole page on a fake node. One town: no tab title, no row of town
 * tabs, and the "only admin" hint is one line under the member list. Two towns, or a wide screen: as before. */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { createFakeNode } from "../testing/fake-node.mjs";
import { ME_FULL, managedNode } from "../testing/managed-fixtures.mjs";
import { stubNarrow } from "../testing/narrow-media.mjs";
import { twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, polls, unmountPage } from "../testing/page.mjs";

const HINT = "#second-admin-hint";
const LONG = "You are the only admin of this town. Make another member an admin (⋯ → Make admin). Then an admin can still manage the town if you lose this computer.";
const SHORT = "You are the only admin. To add one, tap ⋯ → Make admin.";

beforeEach(() => localStorage.clear());
afterEach(unmountPage);

async function open(node, narrow) {
  stubNarrow(narrow);
  const { wrapper } = await mountPage(node, { hash: "peers" });
  await polls(node, 1);
  return wrapper;
}
const oneTown = () => managedNode({ meRole: "admin", admins: [ME_FULL] });

describe("one town on a narrow screen", () => {
  it("has no tab title and no row of town tabs", async () => {
    const w = await open(oneTown(), true);
    expect(w.find("#sec-peers .tab-title").exists()).toBe(false);
    expect(w.find("#peers-net-tabs").exists()).toBe(false);
    expect(w.find("#peers-tabhead").exists()).toBe(true);
  });

  it("shows the short hint under the member list, and only there", async () => {
    const w = await open(oneTown(), true);
    const hints = w.findAll("#sec-peers " + HINT);
    expect(hints).toHaveLength(1);
    expect(hints[0].text()).toBe(SHORT);
    expect(w.get("#peers-list").element.compareDocumentPosition(hints[0].element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("two towns on a narrow screen", () => {
  it("keeps the tab title and the row of town tabs", async () => {
    const w = await open(createFakeNode(twoNets()), true);
    expect(w.get("#sec-peers .tab-title").text()).toBe("Towns");
    expect(w.find("#peers-net-tabs").exists()).toBe(true);
  });
});

describe("one town on a wide screen", () => {
  it("keeps the tab title, the row of town tabs and the long hint above the list", async () => {
    const w = await open(oneTown(), false);
    expect(w.get("#sec-peers .tab-title").text()).toBe("Towns");
    expect(w.find("#peers-net-tabs").exists()).toBe(true);
    const hint = w.get("#sec-peers " + HINT);
    expect(hint.text()).toBe(LONG);
    expect(hint.element.compareDocumentPosition(w.get("#peers-list").element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
