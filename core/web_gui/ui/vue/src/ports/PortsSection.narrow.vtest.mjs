/* The intro of "Shared ports" on a narrow screen: with one town it sits in a closed `details`; with two towns, or on a
 * wide screen, it stays a plain paragraph. */

import { afterEach, describe, expect, it } from "vitest";
import { demoConfig, demoState } from "../testing/demo-node.mjs";
import { createFakeNode } from "../testing/fake-node.mjs";
import { stubNarrow } from "../testing/narrow-media.mjs";
import { twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, polls, unmountPage } from "../testing/page.mjs";

afterEach(unmountPage);

async function open(node, narrow, hash) {
  stubNarrow(narrow);
  const { wrapper } = await mountPage(node, { hash });
  await polls(node, 1);
  return wrapper;
}
const two = () => {
  const opts = twoNets();
  for (const st of [opts.state, opts.slots[1].state]) st.ports = { published: [], network: [] };
  return createFakeNode(opts);
};
const one = () => createFakeNode({ state: demoState(), config: demoConfig() });

describe("shared ports intro", () => {
  it("one town, narrow: a closed details with the summary and the text inside", async () => {
    const w = await open(one(), true, "peers/main/services");
    const d = w.get("#ports-lead-details");
    expect(d.get("summary").text()).toBe("What are shared ports?");
    expect(d.element.open).toBe(false);
    expect(d.get("#ports-lead").text()).toContain("Members can share a program");
  });

  it("one town, wide: a plain paragraph", async () => {
    const w = await open(one(), false, "peers/main/services");
    expect(w.find("#ports-lead-details").exists()).toBe(false);
    expect(w.get("#ports-lead").text()).toContain("Members can share a program");
  });

  it("two towns, narrow: a plain paragraph", async () => {
    const w = await open(two(), true, "peers/main/services");
    expect(w.find("#ports-lead-details").exists()).toBe(false);
    expect(w.get("#ports-lead").exists()).toBe(true);
  });
});
