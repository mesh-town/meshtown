/* "Sites shared with you" with two networks: "Use" writes the list of the network of the page only, and a name used in both is shown.
 * The fake node has two networks: A = "friends" (the main slot), B = "my devices". */

import { afterEach, describe, expect, it } from "vitest";
import { createFakeNode } from "../testing/fake-node.mjs";
import { NET_B, twoNets } from "../testing/overview-fixtures.mjs";
import { mountPage, polls, settle, unmountPage } from "../testing/page.mjs";
import { SELF_FULL } from "../testing/section.mjs";

const PUT_A = "/api/config";
const PUT_B = "/api/net/" + NET_B + "/config";
const ALICE = "a11ce".padEnd(64, "1");
const PEER_ONE = "B".repeat(64);
const WIKI = "wiki.corp.example";
const row = (node, nodeName, over = {}) => ({ node, node_name: nodeName, online: true, name: WIKI, ports: [443, 80], shared: true, used: false, last_error: null, ...over });
const TWO_TOWNS = WIKI + " is also used in ";
const REFUSES = ". Mesh Town refuses it until you stop using one of them.";

afterEach(unmountPage);

describe("a second network", () => {
  it("second_network_saves_its_own_list: Use writes the used_sites of B, and A is not written", async () => {
    const { wrapper, node } = await setup(NET_B, { a: { used: [{ node: PEER_ONE, name: "other.example" }] }, b: { rows: [row(ALICE, "alice")], used: [{ node: ALICE, name: "keep.example" }] } });
    await wrapper.get(`[data-site-use="${ALICE}/${WIKI}"]`).trigger("click");
    await settle();
    document.querySelector("#member-confirm-yes").click();
    await settle();
    expect(putPaths(node)).toEqual([PUT_B]);
    expect(usedOf(node, PUT_B)).toEqual([{ node: ALICE, name: "keep.example" }, { node: ALICE, name: WIKI }]);
  });

  it("Stop using in the main network writes the main config", async () => {
    const { wrapper, node } = await setup("main", { a: { rows: [row(PEER_ONE, "peer-one", { used: true })], used: [{ node: PEER_ONE, name: WIKI }] } });
    await wrapper.get(`[data-site-stop-using="${PEER_ONE}/${WIKI}"]`).trigger("click");
    await settle();
    expect(putPaths(node)).toEqual([PUT_A]);
    expect(usedOf(node, PUT_A)).toEqual([]);
  });

  it("same_name_in_two_towns_is_shown: each town names the other one", async () => {
    const sides = { a: { rows: [row(PEER_ONE, "peer-one", { used: true })] }, b: { rows: [row(ALICE, "alice", { used: true })] } };
    const first = await setup("main", sides);
    expect(first.wrapper.get(`[data-site-net-row="${PEER_ONE}/${WIKI}"] [data-site-two-towns]`).text()).toBe(TWO_TOWNS + "my devices" + REFUSES);
    unmountPage();
    const second = await setup(NET_B, sides);
    expect(second.wrapper.get(`[data-site-net-row="${ALICE}/${WIKI}"] [data-site-two-towns]`).text()).toBe(TWO_TOWNS + "friends" + REFUSES);
  });

  it("no warning when only one town uses the name, or when this row is not the used one", async () => {
    const { wrapper } = await setup("main", { a: { rows: [row(PEER_ONE, "peer-one", { used: true })] }, b: { rows: [row(ALICE, "alice")] } });
    expect(wrapper.find("[data-site-two-towns]").exists()).toBe(false);
    unmountPage();
    const other = await setup("main", { a: { rows: [row(PEER_ONE, "peer-one")] }, b: { rows: [row(ALICE, "alice", { used: true })] } });
    expect(other.wrapper.find("[data-site-two-towns]").exists()).toBe(false);
  });
});

// Setup and helpers.

/** One side of the fake node (`rows`: the `network_sites` of the state, `used`: the config's `ports.used_sites`, `peers`). */
function applySide(state, config, { rows = [], used = [], peers = null }) {
  state.ports = { published: [], network: [], own_sites: [], network_sites: rows };
  config.ports = { published: [], devices: [], sites: [], used_sites: used, opened: [] };
  if (peers) state.peers = peers;
}

const peersOfB = () => [
  { self: true, online: true, id: "aaaa1111", id_full: SELF_FULL, name: "finch-unwary", country: "RU" },
  { id: "a11ce000", id_full: ALICE, name: "alice", country: "DE", online: true },
];

/** The page on a node with two networks, opened on Shared services of `slot`. */
async function setup(slot, { a = {}, b = {} } = {}) {
  const opts = twoNets();
  applySide(opts.state, opts.config, a);
  applySide(opts.slots[1].state, opts.slots[1].config, { peers: peersOfB(), ...b });
  const node = createFakeNode(opts);
  const { wrapper } = await mountPage(node, { hash: "peers/" + slot + "/services" });
  await polls(node, 1);
  return { wrapper, node };
}

const puts = (node) => node.calls.filter((c) => c.method === "PUT");
const putPaths = (node) => puts(node).map((c) => c.path);
const usedOf = (node, path) => puts(node).filter((c) => c.path === path).at(-1).body.config.ports.used_sites;
