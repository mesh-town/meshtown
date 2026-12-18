/* "Exit via…": the exits of a town stand in one tile group under the town title; "Directly" has its own group. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { STORE_KEY } from "../../core/store.ts";
import { netsStore } from "../../testing/nets-store.mjs";
import ExitCard from "./ExitCard.vue";
import { NETS_EXIT_NONE_IN } from "../nets-texts.ts";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const X = "D".repeat(64);
const Y = "E".repeat(64);
const Z = "F".repeat(64);
let wrapper;

afterEach(() => wrapper?.unmount());

const net = (id, offers, exits = [], proxy = true) => ({ id, label: id === "main" ? "friends" : "work", offers, exits, proxy });
const twoNets = (offers) => [net("main", offers, [], true), net("k7q2xa", [Y], [], false)];

function show(specs) {
  wrapper = mount(ExitCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: netsStore(specs) } } });
  return wrapper;
}
const groups = () => wrapper.findAll(".exit-tiles");
const slotIds = (el) => [...el.querySelectorAll("input.exit-choice")].map((i) => i.getAttribute("data-id"));

describe("ExitCard tiles", () => {
  it("puts the exits of a town in one tile group under its title", () => {
    show(twoNets([X, Z]));
    const title = wrapper.get('h3[data-slot="main"]').element;
    const group = wrapper.get('.exit-tiles[data-slot="main"]').element;
    expect(title.nextElementSibling).toBe(group);
    expect(slotIds(group)).toEqual([X, Z]);
    expect(slotIds(wrapper.get('.exit-tiles[data-slot="k7q2xa"]').element)).toEqual([Y]);
  });

  it("shows the full country name on hover", () => {
    const store = netsStore([net("main", [X])]);
    store.slots.main.state.peers.find((p) => p.id_full === X).country = "FR";
    wrapper = mount(ExitCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
    const label = wrapper.get(`.exit-label-text[data-id="${X}"]`);
    expect(label.attributes("title")).toBe("France");
    expect(label.text()).toContain(" · FR");
  });

  it("draws one town tile group without a title for one town", () => {
    show([net("main", [X, Z])]);
    expect(wrapper.findAll(".exit-tiles[data-slot]")).toHaveLength(1);
    expect(wrapper.findAll(".exit-group-title")).toHaveLength(0);
  });

  it("draws no tile group for a town without exits", () => {
    show([net("main", [X]), net("k7q2xa", [], [], false)]);
    expect(wrapper.find('.exit-tiles[data-slot="k7q2xa"]').exists()).toBe(false);
    expect(wrapper.get(".exit-group-none").text()).toBe(NETS_EXIT_NONE_IN);
  });

  it("keeps the direct choice first and out of the town tile groups", () => {
    for (const specs of [[net("main", [X])], twoNets([X])]) {
      wrapper?.unmount();
      show(specs);
      const first = groups()[0];
      expect(first.attributes("data-slot")).toBeUndefined();
      expect(first.findAll("input")).toHaveLength(1);
      expect(first.find("#exit-direct").exists()).toBe(true);
      expect(first.get("label").classes()).toContain("exit-tile");
    }
  });

  it("puts the not-offered hint after the tiles of its town", () => {
    show([net("main", [{ full: X, exit: false }], [X])]);
    const hint = wrapper.get(".exit-not-offered").element;
    const group = wrapper.get('.exit-tiles[data-slot="main"]').element;
    expect(group.contains(hint)).toBe(false);
    expect(Boolean(group.compareDocumentPosition(hint) & Node.DOCUMENT_POSITION_FOLLOWING)).toBe(true);
  });
});
