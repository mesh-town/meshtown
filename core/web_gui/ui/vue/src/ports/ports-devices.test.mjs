/* `ports-devices.ts`: the address check and the edits of the two lists. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { devicePortOf, listsAfterAdd, listsAfterEdit, listsAfterRemove } from "./ports-devices.ts";
import { PORTS_DEVICE_ERROR_ADDRESS } from "./ports-texts.ts";

const APP = { port: 80, name: "site", for: "all" };
const DEV = { port: 8080, name: "cam", address: "192.168.1.50:80", for: ["AA"] };
const lists = (published = [APP], devices = [DEV]) => ({ published, devices });

describe("devicePortOf", () => {
  it("an IPv4 address with a port gives the port", () => {
    assert.equal(devicePortOf("192.168.1.50:80"), 80);
    assert.equal(devicePortOf(" 10.0.0.1:65535 "), 65535);
  });

  it("anything else gives null: no port, port 0, a long port, an IPv6 address, a name, a big octet", () => {
    for (const bad of ["192.168.1.50", "192.168.1.50:0", "192.168.1.50:65536", "[fe80::1]:80", "::1", "cam.local:80", "192.168.1.256:80", "192.168.01.5:80", "", null]) {
      assert.equal(devicePortOf(bad), null, String(bad));
    }
  });
});

describe("listsAfterAdd", () => {
  const add = (over) => listsAfterAdd(lists(), { port: 81, name: "x", audience: "all", proto: "tcp", address: null, ...over });

  it("a port of this computer: the request has only ports.published", () => {
    const res = add({});
    assert.deepEqual(Object.keys(res.changes), ["ports.published"]);
    assert.deepEqual(res.changes["ports.published"], [APP, { port: 81, name: "x", for: "all" }]);
  });

  it("a device: the request has only ports.devices, the entry has the address", () => {
    const res = add({ address: " 192.168.1.9:22 " });
    assert.deepEqual(Object.keys(res.changes), ["ports.devices"]);
    assert.deepEqual(res.changes["ports.devices"][1], { port: 81, name: "x", address: "192.168.1.9:22", for: "all" });
  });

  it("an empty port takes the port of the device", () => {
    assert.equal(add({ port: "", address: "192.168.1.9:22" }).changes["ports.devices"][1].port, 22);
    assert.equal(add({ port: "", address: null }).error, "A port is a number from 1 to 65535.");
  });

  it("TCP and UDP make two records with one address", () => {
    const rows = add({ proto: "both", address: "192.168.1.9:22" }).changes["ports.devices"].slice(1);
    assert.deepEqual(rows, [
      { port: 81, name: "x", address: "192.168.1.9:22", for: "all" },
      { port: 81, proto: "udp", name: "x", address: "192.168.1.9:22", for: "all" },
    ]);
  });

  it("a bad address gives the error and no changes", () => {
    for (const address of ["192.168.1.9", "[fe80::1]:80", "192.168.1.9:0", ""]) {
      assert.deepEqual(add({ address }), { error: PORTS_DEVICE_ERROR_ADDRESS }, address);
    }
  });

  it("a number of the other list is taken for the same protocol only", () => {
    assert.equal(add({ port: 8080 }).error, "Port 8080 is already shared.");
    assert.equal(add({ port: 80, address: "192.168.1.9:22" }).error, "Port 80 is already shared.");
    assert.equal(add({ port: 8080, proto: "udp" }).error, undefined);
    assert.equal(add({ port: 8080, proto: "both" }).error, "Port 8080 is already shared.");
  });
});

describe("listsAfterEdit", () => {
  const edit = (over) => listsAfterEdit(lists(), { port: 80, proto: "tcp", name: "n", audience: "all", address: null, ...over });

  it("an edit without a change of the source sends one list", () => {
    assert.deepEqual(Object.keys(edit({}).changes), ["ports.published"]);
    const res = edit({ port: 8080, address: "10.0.0.2:81" });
    assert.deepEqual(Object.keys(res.changes), ["ports.devices"]);
    assert.deepEqual(res.changes["ports.devices"], [{ port: 8080, name: "n", address: "10.0.0.2:81", for: "all" }]);
  });

  it("a row moves to the other list with its name and audience in one change", () => {
    const toApp = edit({ port: 8080, name: "cam", audience: ["AA"] });
    assert.deepEqual(toApp.changes, { "ports.devices": [], "ports.published": [APP, { port: 8080, name: "cam", for: ["AA"] }] });
    const toDev = edit({ address: "10.0.0.2:81", name: "site" });
    assert.deepEqual(toDev.changes, { "ports.published": [], "ports.devices": [DEV, { port: 80, name: "site", address: "10.0.0.2:81", for: "all" }] });
  });

  it("errors: a missing row, an empty member list, a bad address", () => {
    assert.equal(edit({ port: 99 }).error, "Port 99 is not shared.");
    assert.equal(edit({ audience: [] }).error, "Choose at least one member.");
    assert.equal(edit({ address: "x" }).error, PORTS_DEVICE_ERROR_ADDRESS);
  });
});

describe("listsAfterRemove", () => {
  it("a device leaves ports.published out of the request, and the other way round", () => {
    assert.deepEqual(listsAfterRemove(lists(), 8080, "tcp"), { "ports.devices": [] });
    assert.deepEqual(listsAfterRemove(lists(), 80, "tcp"), { "ports.published": [] });
  });
});

describe("a number in both lists (a hand-edited file): the node serves the ports.published row", () => {
  const twin = { ...DEV, port: 80 };
  const both = lists([APP], [twin]);
  const edit = (address) => listsAfterEdit(both, { port: 80, proto: "tcp", name: "n", audience: "all", address });

  it("an edit changes the served row, not the device", () => {
    assert.deepEqual(edit(null).changes, { "ports.published": [{ ...APP, name: "n" }] });
  });

  it("a move to the device leaves one row for the number", () => {
    assert.deepEqual(edit("10.0.0.5:80").changes, {
      "ports.published": [], "ports.devices": [{ port: 80, name: "n", address: "10.0.0.5:80", for: "all" }],
    });
  });

  it("stop sharing removes the number from both lists", () => {
    assert.deepEqual(listsAfterRemove(both, 80, "tcp"), { "ports.devices": [], "ports.published": [] });
  });
});
