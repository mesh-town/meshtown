/* "Choose an exit" with countries: the "Any in …" tile, its mark, its lines and the hint under the list. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { api } from "../../core/api.ts";
import { STORE_KEY } from "../../core/store.ts";
import { netsStore } from "../../testing/nets-store.mjs";
import ExitCard from "./ExitCard.vue";

vi.mock("../../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const AA = "A1".repeat(32);
const BB = "B1".repeat(32);
let wrapper;

beforeEach(() => {
  localStorage.clear();
  api.mockReset();
  api.mockImplementation(async (method, path, body) => ({ rev: 2, config: body?.config }));
});
afterEach(() => wrapper?.unmount());

// Two members in Sweden; `country` is chosen and the second member carries the traffic.
function show({ country = null, strict = true } = {}) {
  const store = netsStore([{ id: "main", label: "a", offers: [AA, BB], exits: [], proxy: true }]);
  const state = store.slots.main.state;
  state.peers.forEach((p) => { if (!p.self) p.country = "SE"; });
  state.socks = { ...state.socks, strict };
  if (country) {
    const peer = state.peers.find((p) => p.id_full === BB);
    state.route = { state: "exit", country, exits: [{ ...peer, active: true, by_country: true }] };
    store.config.route.country = country;
  }
  wrapper = mount(ExitCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  return wrapper;
}

const anyTile = () => wrapper.get('input[data-country="SE"]');
const checked = () => wrapper.findAll('input[type="radio"]').filter((i) => i.element.checked);
const hint = () => wrapper.get("#exit-list-hint").text();
const puts = () => api.mock.calls.filter(([method]) => method === "PUT");

describe("ExitCard countries", () => {
  it("sends one PUT for a click on Any in Sweden", async () => {
    show();
    expect(anyTile().element.closest("label").textContent).toContain("Any in Sweden");
    await anyTile().setValue();
    await flushPromises();
    expect(puts()).toHaveLength(1);
    expect(puts()[0][2].config.route).toEqual({ exits: [], country: "SE" });
  });

  it("returns the former mark when the node refuses", async () => {
    show();
    api.mockRejectedValue(new Error("no"));
    await anyTile().setValue();
    await flushPromises();
    expect(checked().map((i) => i.attributes("id"))).toEqual(["exit-direct"]);
  });

  it("marks the country, not the member that carries the traffic", () => {
    show({ country: "SE" });
    expect(checked()).toHaveLength(1);
    expect(checked()[0].element).toBe(anyTile().element);
  });

  it("says which member carries the traffic", () => {
    show({ country: "SE" });
    expect(wrapper.get('.exit-meta[data-country="SE"]').text()).toBe("now through exit-b");
  });

  it("counts the online members without a chosen country", () => {
    show();
    expect(wrapper.get('.exit-meta[data-country="SE"]').text()).toBe("2 of 2 online");
  });

  it("explains the chosen country with and without the strict choice", () => {
    show({ country: "SE" });
    expect(hint()).toContain("Sites open through any online exit in Sweden. If none is online, sites don't open.");
    wrapper.unmount();
    show({ country: "SE", strict: false });
    expect(hint()).toContain("If none is online, sites open directly.");
  });
});
