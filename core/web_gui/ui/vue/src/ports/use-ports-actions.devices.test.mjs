/* `use-ports-actions.ts`: shared devices — the lists of the request, the refusals, the second network. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { ApiError } from "../core/api.ts";
import { createStore } from "../core/store.ts";
import { usePortsActions } from "./use-ports-actions.ts";

const APP = { port: 80, name: "site", for: "all" };
const DEV = { port: 8080, name: "cam", address: "192.168.1.50:80", for: ["AA"] };
const SLOT = "k7q2xa";

function setup({ fail = null } = {}) {
  const store = createStore();
  store.config = { ports: { published: [APP], devices: [DEV], opened: [] }, other: 1 };
  store.configRev = 3;
  store.slots[SLOT] = { id: SLOT, brief: null, state: null, members: null, config: { ports: { published: [], devices: [], opened: [] } }, configRev: 5, configMeta: null, bootId: null };
  const on = { slot: "main" };
  const calls = [];
  const api = async (method, path, body) => {
    calls.push({ method, path, body: JSON.parse(JSON.stringify(body)) });
    if (fail) throw fail;
    return { config: body.config, rev: body.rev + 1 };
  };
  const actions = usePortsActions(store, () => on.slot, { api, busTarget: new EventTarget(), setTimer: () => 0 });
  return { calls, actions, on };
}

const ports = (call) => call.body.config.ports;
const REFUSAL = new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.devices", message: "This address is not allowed." }] });

describe("shared devices", () => {
  it("add_device_writes_devices_only", async () => {
    const w = setup();
    assert.equal(await w.actions.publish(81, "tv", "all", "tcp", "192.168.1.9:22"), true);
    assert.deepEqual(ports(w.calls[0]).devices, [DEV, { port: 81, name: "tv", address: "192.168.1.9:22", for: "all" }]);
    assert.deepEqual(ports(w.calls[0]).published, [APP]);
    assert.equal(w.calls.length, 1);
  });

  it("edit_to_this_computer_moves_row_in_one_request", async () => {
    const w = setup();
    assert.equal(await w.actions.edit(8080, "cam", ["AA"], "tcp", null), true);
    assert.equal(w.calls.length, 1);
    assert.deepEqual(ports(w.calls[0]).devices, []);
    assert.deepEqual(ports(w.calls[0]).published, [APP, { port: 8080, name: "cam", for: ["AA"] }]);
  });

  it("edit_to_another_device_moves_row_in_one_request", async () => {
    const w = setup();
    assert.equal(await w.actions.edit(80, "site", "all", "tcp", "10.0.0.2:81"), true);
    assert.equal(w.calls.length, 1);
    assert.deepEqual(ports(w.calls[0]).published, []);
    assert.deepEqual(ports(w.calls[0]).devices, [DEV, { port: 80, name: "site", address: "10.0.0.2:81", for: "all" }]);
  });

  it("port_taken_in_other_list_shows_error", async () => {
    const w = setup();
    assert.equal(await w.actions.publish(8080, "", "all", "tcp"), false);
    assert.equal(w.actions.addError.value, "Port 8080 is already shared.");
    assert.equal(await w.actions.publish(80, "", "all", "tcp", "192.168.1.9:22"), false);
    assert.equal(w.calls.length, 0);
    assert.equal(await w.actions.publish(8080, "", "all", "udp"), true);
  });

  it("default_port_from_device_address", async () => {
    const w = setup();
    await w.actions.publish("", "", "all", "tcp", "192.168.1.9:22");
    assert.equal(ports(w.calls[0]).devices[1].port, 22);
  });

  it("bad_device_address_shows_error", async () => {
    const w = setup();
    for (const address of ["", "[fe80::1]:80", "192.168.1.9:0", "192.168.1.9"]) {
      assert.equal(await w.actions.publish(81, "x", "all", "tcp", address), false);
      assert.equal(w.actions.addError.value, "Write an IPv4 address and a port, for example 192.168.1.50:80.", address);
    }
    assert.equal(w.calls.length, 0);
  });

  it("tcp_and_udp_make_two_records_with_one_address", async () => {
    const w = setup();
    await w.actions.publish(53, "dns", "all", "both", "192.168.1.9:53");
    const added = ports(w.calls[0]).devices.slice(1);
    assert.deepEqual(added.map((d) => [d.port, d.proto ?? "tcp", d.address]), [[53, "tcp", "192.168.1.9:53"], [53, "udp", "192.168.1.9:53"]]);
  });

  it("unpublish_device_leaves_published_untouched", async () => {
    const w = setup();
    await w.actions.unpublish(8080);
    assert.deepEqual(ports(w.calls[0]).devices, []);
    assert.deepEqual(ports(w.calls[0]).published, [APP]);
  });

  it("node_refusal_of_address_is_shown_at_the_form", async () => {
    const w = setup({ fail: REFUSAL });
    assert.equal(await w.actions.publish(81, "x", "all", "tcp", "172.16.0.1:80"), false);
    assert.equal(w.actions.addError.value, "This address is not allowed.");
    assert.equal(w.actions.saveStatus.value.text, "");
  });

  it("node_refusal_of_address_is_shown_at_the_editor_when_the_request_has_both_lists", async () => {
    const w = setup({ fail: REFUSAL });
    assert.equal(await w.actions.edit(80, "site", "all", "tcp", "172.16.0.1:80"), false);
    assert.deepEqual(ports(w.calls[0]).published, []);
    assert.equal(ports(w.calls[0]).devices.length, 2);
    assert.equal(w.actions.editError.value, "This address is not allowed.");
  });

  it("second_network_saves_its_own_lists", async () => {
    const w = setup();
    w.on.slot = SLOT;
    await w.actions.publish(81, "tv", "all", "tcp", "192.168.1.9:22");
    assert.match(w.calls[0].path, new RegExp(SLOT));
    assert.deepEqual(ports(w.calls[0]).devices, [{ port: 81, name: "tv", address: "192.168.1.9:22", for: "all" }]);
    assert.deepEqual(ports(w.calls[0]).published, []);
  });
});
