/* "Connection for exit traffic" in Settings → Advanced (`ExitIfaceBlock`): one field `#you-exit-iface` for each town whose
 * switch "let members open sites" is on; with two or more towns the town name stands above its field. The whole page runs
 * on a fake node. */

import { afterEach, describe, expect, it } from "vitest";
import { createFakeNode } from "../testing/fake-node.mjs";
import { twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, openTab, unmountPage } from "../testing/page.mjs";
import { baseConfig, baseState } from "../testing/section.mjs";

afterEach(unmountPage);

const cfg = (enabled) => baseConfig({ exit: { enabled } });

async function open(opts) {
  const node = createFakeNode(opts);
  const { wrapper } = await mountPage(node);
  await openTab(wrapper, "settings");
  return wrapper.get("#settings-expert-details");
}

const fields = (adv) => adv.findAll("select[id^=you-exit-iface]");
const titles = (adv) => adv.findAll("#settings-exit-iface h3").map((h) => h.text());

describe("SettingsSection.exit-iface", () => {
  it("field: one town with exit on: one field in Advanced, no town name", async () => {
    const adv = await open({ state: baseState(), config: cfg(true) });
    expect(fields(adv)).toHaveLength(1);
    expect(titles(adv)).toEqual([]);
    expect(adv.text()).toContain("Connection for exit traffic");
  });

  it("field: exit off: no field", async () => {
    const adv = await open({ state: baseState(), config: cfg(false) });
    expect(fields(adv)).toHaveLength(0);
  });

  it("field: two towns, exit on in both: two fields, each under its town name", async () => {
    const opts = twoNets({ config: cfg(true) });
    opts.config = cfg(true);
    const adv = await open(opts);
    expect(fields(adv)).toHaveLength(2);
    expect(titles(adv)).toEqual(["friends", "my devices"]);
  });

  it("field: two towns, exit on in one: one field under the name of that town", async () => {
    const opts = twoNets({ config: cfg(true) });
    opts.config = cfg(false);
    const adv = await open(opts);
    expect(fields(adv)).toHaveLength(1);
    expect(titles(adv)).toEqual(["my devices"]);
  });

  it("two towns with exit on: two selects with different ids, each label for equals its select id", async () => {
    const opts = twoNets({ config: cfg(true) });
    opts.config = cfg(true);
    const adv = await open(opts);
    const ids = fields(adv).map((s) => s.attributes("id"));
    expect(new Set(ids).size).toBe(2);
    for (const id of ids) {
      expect(adv.findAll(`label[for="${id}"]`)).toHaveLength(1);
      expect(adv.findAll(`[id="${id}"]`)).toHaveLength(1);
    }
  });

  it("one town: id is exactly you-exit-iface", async () => {
    const adv = await open({ state: baseState(), config: cfg(true) });
    expect(fields(adv).map((s) => s.attributes("id"))).toEqual(["you-exit-iface"]);
  });
});
