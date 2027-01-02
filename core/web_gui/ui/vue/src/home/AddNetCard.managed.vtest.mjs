/* "Add another network": creating a network (the name only is sent), and the line that says what a pasted
 * invite leads to. Same fake node as in `AddNetCard.vtest.mjs`: two networks and one empty slot handed out by `POST /api/nets`. */

import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../core/api.ts";
import { acceptOverview, parseOverview } from "../core/overview.ts";
import { STORE_KEY, createStore } from "../core/store.ts";
import { TOKEN_KEY } from "../core/token.ts";
import { shown, visibleText } from "../testing/dom.mjs";
import { createFakeNode } from "../testing/fake-node.mjs";
import { membersReply, selfRow } from "../testing/members-fixtures.mjs";
import { twoNets } from "../testing/overview-fixtures.mjs";
import { settle } from "../testing/page.mjs";
import { baseState } from "../testing/section.mjs";
import AddNetCard from "./AddNetCard.vue";
import { useNetBanner } from "./add-net-banner.ts";
import { resetNetBanner } from "../testing/net-banner.mjs";
import { INSPECT_DELAY_MS } from "./join/inspect-preview.ts";

const FRESH = "neta22";
const INVITE = "mesh2-ABCDEFGH";
const CREATE_TAB = "Create";
const INSPECT = "/api/network/inspect";
const MANAGED_LINE = 'Town "work" · Admins decide who joins';
const MANAGED_BANNER =
  'You created "work" and you\'re its admin. Nobody else is here yet. To add a member to "work", click "Invite a member". ' +
  "When someone joins, make a second member an admin (⋯ → Make admin). Nobody can manage a town that has no admin.";

let mounted;

beforeEach(() => {
  sessionStorage.clear();
  location.hash = "";
  resetNetBanner();
});
afterEach(() => {
  vi.useRealTimers();
  mounted.wrapper.unmount();
  location.hash = "";
  expect(mounted.node.unexpected).toEqual([]);
});

describe("creating a network", () => {
  it("sends the name to the slot's own address", async () => {
    const card = await setup();
    answersCreate(card.node);
    await card.when.clicked(CREATE_TAB);
    await card.when.typed("work");
    await card.when.clicked("Create town");
    expect(card.postedPaths()).toEqual(["/api/nets", "/api/net/" + FRESH + "/network/create"]);
    expect(card.postedBodies()).toEqual([{}, { label: "work" }]);
    expect(card.wrapper.emitted("done")).toEqual([["created", FRESH]]);
  });

  it("Enter in the name field creates it, and a second Enter sends nothing more", async () => {
    const card = await setup();
    answersCreate(card.node);
    await card.when.clicked(CREATE_TAB);
    await card.when.typed("work");
    await card.when.enterPressedTwice();
    expect(card.postedPaths()).toEqual(["/api/nets", "/api/net/" + FRESH + "/network/create"]);
    expect(card.wrapper.emitted("done")).toEqual([["created", FRESH]]);
  });

  it("leaves a banner on the new tab: you are its admin", async () => {
    const card = await setup();
    answersCreate(card.node);
    await card.when.clicked(CREATE_TAB);
    await card.when.typed("work");
    await card.when.clicked("Create town");
    expect(useNetBanner().banner.value).toEqual({ slot: FRESH, text: MANAGED_BANNER });
  });

  it("an empty name is refused as before, nothing is sent", async () => {
    const card = await setup();
    await card.when.clicked(CREATE_TAB);
    await card.when.clicked("Create town");
    expect(card.alerts()).toEqual(['Enter a name, for example "family".']);
    expect(card.postedPaths()).toEqual([]);
  });
});

describe("a pasted invite", () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] }));

  it("says nothing and asks nothing before the pause in typing is over", async () => {
    const card = await setup();
    answersInspect(card.node, { label: "work", id_hex: "ab12" });
    await card.when.typed(INVITE);
    expect(card.exists("#add-net-kind-preview")).toBe(false);
    expect(card.inspectCount()).toBe(0);
  });

  it("then says that admins decide who joins", async () => {
    const card = await setup();
    answersInspect(card.node, { label: "work", id_hex: "ab12" });
    await card.when.typed(INVITE);
    await card.when.pauseOver();
    expect(card.get("#add-net-kind-preview").text()).toBe(MANAGED_LINE);
    expect(card.inspectBodies()).toEqual([{ key: INVITE }]);
  });

  it("a key without a name has a line without a name", async () => {
    const card = await setup();
    answersInspect(card.node, { label: null, id_hex: "ab12" });
    await card.when.typed(INVITE);
    await card.when.pauseOver();
    expect(card.get("#add-net-kind-preview").text()).toBe("Town · Admins decide who joins");
  });

  it("an emptied field takes the line away", async () => {
    const card = await setup();
    answersInspect(card.node, { label: "work", id_hex: "ab12" });
    await card.when.typed(INVITE);
    await card.when.pauseOver();
    await card.when.typed("");
    expect(card.exists("#add-net-kind-preview")).toBe(false);
  });

  it("is not shown in create mode", async () => {
    const card = await setup();
    answersInspect(card.node, { label: "work", id_hex: "ab12" });
    await card.when.typed(INVITE);
    await card.when.pauseOver();
    await card.when.clicked(CREATE_TAB);
    expect(card.exists("#add-net-kind-preview")).toBe(false);
  });

  it("does not change the join: the key alone goes to the slot", async () => {
    const card = await setup();
    answersInspect(card.node, { label: "work", id_hex: "ab12" });
    answersJoin(card.node);
    await card.when.typed(INVITE);
    await card.when.pauseOver();
    await card.when.submitted();
    expect(card.joinBodies()).toEqual([{ key: INVITE }]);
    expect(card.wrapper.emitted("done")).toEqual([["joined", FRESH]]);
  });

  describe("the node refuses to describe it (422)", () => {
    it("there is no line and no error", async () => {
      const card = await setup();
      answersInspect(card.node, { status: 422, body: { error: "invalid_key", message: "Not an invite" } });
      await card.when.typed(INVITE);
      await card.when.pauseOver();
      expect(card.inspectCount()).toBe(1);
      expect(card.exists("#add-net-kind-preview")).toBe(false);
      expect(card.alerts()).toEqual([]);
    });

    it("\"Join\" still works", async () => {
      const card = await setup();
      answersInspect(card.node, { status: 422, body: { error: "invalid_key", message: "Not an invite" } });
      answersJoin(card.node);
      await card.when.typed(INVITE);
      await card.when.pauseOver();
      await card.when.submitted();
      expect(card.joinBodies()).toEqual([{ key: INVITE }]);
      expect(card.wrapper.emitted("done")).toEqual([["joined", FRESH]]);
    });
  });
});

async function setup({ opts = withFreshSlot(twoNets()) } = {}) {
  const node = createFakeNode(opts);
  vi.stubGlobal("fetch", node.fetch);
  sessionStorage.setItem(TOKEN_KEY, "test-token");
  const store = createStore();
  acceptOverview(store, parseOverview(await api("GET", "/api/overview")));
  const wrapper = mount(AddNetCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  await settle();
  mounted = { wrapper, node };
  return cardOf(wrapper, node);
}

const compact = (text) => text.replace(/\s+/g, " ").trim();

function cardOf(wrapper, node) {
  const root = () => wrapper.get("#add-net-card");
  const controls = () => root().findAll("button, a").filter((c) => shown(c.element));
  const textFields = () => root().findAll("input[type=text]").filter((i) => shown(i.element));
  const posts = () => node.calls.filter((c) => c.method === "POST");
  const inspects = () => posts().filter((c) => c.path === INSPECT);
  return {
    wrapper, node,
    get: (selector) => root().get(selector),
    exists: (selector) => root().find(selector).exists(),
    text: () => compact(visibleText(root().element)),
    alerts: () => root().findAll("[role=alert]").filter((a) => shown(a.element) && compact(a.text()) !== "").map((a) => compact(a.text())),
    postedPaths: () => posts().map((c) => c.path),
    postedBodies: () => posts().map((c) => c.body),
    inspectCount: () => inspects().length,
    inspectBodies: () => inspects().map((c) => c.body),
    joinBodies: () => posts().filter((c) => c.path.endsWith("/network/join")).map((c) => c.body),
    when: {
      async typed(value) {
        await textFields()[0].setValue(value);
        await settle();
      },
      async pauseOver() {
        await vi.advanceTimersByTimeAsync(INSPECT_DELAY_MS + 1);
        await settle();
      },
      // The main button has the word of the "Join" tab, so it goes by its id.
      async submitted() {
        await root().get("#add-net-btn").trigger("click");
        await settle();
        await settle();
      },
      async enterPressedTwice() {
        const field = root().get("#add-net-label-input");
        void field.trigger("keydown", { key: "Enter" });
        void field.trigger("keydown", { key: "Enter" });
        await settle();
        await settle();
      },
      async clicked(name) {
        const control = controls().find((c) => compact(c.text()) === name);
        expect(control, "a visible control named " + name).toBeDefined();
        await control.trigger("click");
        await settle();
        await settle();
      },
    },
  };
}

// The node holds one empty slot, which `POST /api/nets` hands out.
function withFreshSlot(opts) {
  opts.slots.push({ id: FRESH });
  return opts;
}

const fresh = (node) => node.slotList.find((s) => s.id === FRESH);

// What the node says about a pasted key: an answer or `{ status, body }`.
const answersInspect = (node, answer) => (node.routes["POST " + INSPECT] = answer);

function answersCreate(node) {
  const slot = fresh(node);
  slot.routes["POST /api/network/create"] = () => {
    becomesNetwork(slot, "work", "net-cccc");
    return { key: "mesh2-secret", label: "work", restart: false };
  };
}

function answersJoin(node) {
  const slot = fresh(node);
  slot.routes["POST /api/network/join"] = () => {
    becomesNetwork(slot, "work", "net-cccc");
    return { label: "work", restart: false };
  };
}

function becomesNetwork(slot, label, idHex) {
  slot.joining = false;
  slot.label = label;
  slot.id_hex = idHex;
  slot.state = baseState({ network: { id_hex: idHex, masked: "mesh2-••••-••••" }, peers: [] });
  slot.routes["GET /api/members"] = membersReply({ rows: [selfRow()] });
}
