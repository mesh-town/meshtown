/* The field "Internal network for exit users" in Settings → Advanced (`ExitInternalField`), checked on the whole page
 * on a fake node. Contract: the list is `#you-exit-internal` (a `textarea`, one entry on each line), the button is
 * `#you-exit-internal-save`, the status of saving is `#you-exit-internal-status`. The list is saved as `exit.internal_net`. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createFakeNode } from "../testing/fake-node.mjs";
import { twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, settle, unmountPage } from "../testing/page.mjs";
import { baseConfig } from "../testing/section.mjs";

const BAD_TEXT = "a list of up to 64 entries";

beforeEach(() => localStorage.clear());
afterEach(() => unmountPage());

describe("internal network field", () => {
  it("hidden when exit is off", async () => {
    const page = await open({ exitOn: false });
    expect(page.field().exists()).toBe(false);
    expect(page.wrapper.find("#you-exit-internal-save").exists()).toBe(false);
  });

  it("shows saved entries one per line", async () => {
    const page = await open({ list: ["a.corp.example", "10.20.0.0/16"] });
    expect(page.field().element.value).toBe("a.corp.example\n10.20.0.0/16");
  });

  it("saves trimmed lines", async () => {
    const page = await open();
    await page.whenSaved(" a.corp.example \n\n10.20.0.0/16");
    expect(page.puts()).toHaveLength(1);
    expect(page.puts()[0].config.exit.internal_net).toEqual(["a.corp.example", "10.20.0.0/16"]);
    expect(page.status()).toBe("Saved");
  });

  it("shows the field error", async () => {
    const page = await open({ refuse: true });
    await page.whenSaved("*.com");
    expect(page.status()).toBe(BAD_TEXT);
    expect(page.field().element.value).toBe("*.com");
  });

  it("shows a warning for an uncovered address", async () => {
    const page = await open({ uncovered: [{ name: "wiki.corp.example", address: "10.20.1.5", range: "10.20.1.0/24" }] });
    await page.whenSaved("wiki.corp.example");
    expect(page.warnings()).toEqual(["wiki.corp.example has the private address 10.20.1.5. This address is not in the list. To open this site, add 10.20.1.0/24."]);
  });

  it("shows no warning for an empty answer", async () => {
    const page = await open({ uncovered: [] });
    await page.whenSaved("wiki.corp.example");
    expect(page.warnings()).toEqual([]);
  });

  it("read-only field cannot be saved", async () => {
    const page = await open({ readOnly: ["exit.internal_net"] });
    expect(page.field().attributes("disabled")).toBeDefined();
    expect(page.wrapper.get("#you-exit-internal-save").attributes("disabled")).toBeDefined();
  });
});

describe("add range button", () => {
  const site = { name: "wiki.corp.example", address: "10.20.1.5", range: "10.20.1.0/24" };
  const other = { name: "db.corp.example", address: "10.30.2.5", range: "10.30.2.0/24" };
  const checks = (page) => page.node.calls.filter((c) => c.path === "/api/exit-internal/check").length;

  it("shows an Add button with the range for each warning", async () => {
    const page = await open({ uncovered: [site] });
    await page.whenSaved("wiki.corp.example");
    expect(page.adds()).toEqual(["Add 10.20.1.0/24"]);
    expect(page.warnings()).toHaveLength(1);
  });

  it("Add button appends the range to the list without saving", async () => {
    const page = await open({ uncovered: [site] });
    await page.whenSaved("wiki.corp.example");
    const before = checks(page);
    await page.wrapper.get(".you-exit-internal-add").trigger("click");
    expect(page.field().element.value).toBe("wiki.corp.example\n10.20.1.0/24");
    expect(page.puts()).toHaveLength(1);
    expect(checks(page)).toBe(before);
    expect(page.warnings()).toEqual([]);
  });

  it("Add button adds one line when the text has a trailing newline", async () => {
    const page = await open({ uncovered: [site] });
    await page.whenSaved("a.corp.example");
    await page.field().setValue("a.corp.example\n");
    await page.wrapper.get(".you-exit-internal-add").trigger("click");
    expect(page.field().element.value).toBe("a.corp.example\n10.20.1.0/24");
  });

  it("Add button does not repeat a range that is in the field", async () => {
    const page = await open({ uncovered: [site] });
    await page.whenSaved("wiki.corp.example");
    await page.field().setValue("wiki.corp.example\n10.20.1.0/24");
    await page.wrapper.get(".you-exit-internal-add").trigger("click");
    expect(page.field().element.value).toBe("wiki.corp.example\n10.20.1.0/24");
    expect(page.warnings()).toEqual([]);
  });

  it("two warnings with different ranges stay apart", async () => {
    const page = await open({ uncovered: [site, other] });
    await page.whenSaved("wiki.corp.example\ndb.corp.example");
    await page.wrapper.findAll(".you-exit-internal-add")[0].trigger("click");
    expect(page.field().element.value).toBe("wiki.corp.example\ndb.corp.example\n10.20.1.0/24");
    expect(page.adds()).toEqual(["Add 10.30.2.0/24"]);
    expect(page.warnings()).toHaveLength(1);
  });
});

async function open({ exitOn = true, list, readOnly = [], refuse = false, uncovered = [] } = {}) {
  const opts = twoNets();
  const exit = list === undefined ? { enabled: exitOn } : { enabled: exitOn, internal_net: list };
  opts.config = baseConfig({ exit });
  opts.state = { ...opts.state, exit: { enabled: exitOn } };
  const node = createFakeNode({ ...opts, slots: [opts.slots[0]] });
  if (readOnly.length > 0) {
    node.routes["GET /api/config"] = () => ({ rev: node.rev, config: structuredClone(node.config), file: null, read_only: readOnly, restart_fields: [], restart_pending: [], cli_overrides: [] });
  }
  node.routes["POST /api/exit-internal/check"] = { status: 200, body: { uncovered } };
  if (refuse) {
    node.routes["PUT /api/config"] = { status: 422, body: { error: "invalid", message: "not allowed", fields: [{ path: "exit.internal_net", message: BAD_TEXT }] } };
  }
  return pageOf(node, await mountPage(node, { hash: "settings" }));
}

function pageOf(node, { wrapper, store }) {
  const field = () => wrapper.find("#you-exit-internal");
  const textOf = (selector) => (wrapper.find(selector).exists() ? wrapper.get(selector).text().replace(/\s+/g, " ").trim() : "");
  return {
    node, wrapper, store, field,
    warnings: () => wrapper.findAll(".you-exit-internal-uncovered").map((p) => p.text()),
    adds: () => wrapper.findAll(".you-exit-internal-add").map((b) => b.text()),
    status: () => textOf("#you-exit-internal-status"),
    puts: () => node.calls.filter((c) => c.method === "PUT" && c.path === "/api/config").map((c) => c.body),
    async whenSaved(value) {
      await field().setValue(value);
      await wrapper.get("#you-exit-internal-save").trigger("click");
      await vi.advanceTimersByTimeAsync(0);
      await settle();
    },
  };
}
