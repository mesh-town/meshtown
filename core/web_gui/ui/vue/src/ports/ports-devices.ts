/* Pure logic of the shared devices on the "Shared services (ports)" page: the address check and the edits of the two lists
 * `ports.published` and `ports.devices`. Every edit returns the changes of one request, or the text of the error. */

import type { DevicePortConfig, PortProto, PublishedPortConfig } from "../core/api-types.ts";
import type { ConfigChanges } from "../core/save-config.ts";
import { PORTS_ADD_ERROR_NO_NODES, PORTS_DEVICE_ERROR_ADDRESS, portsAlreadyPublishedText, portsNotPublishedText } from "./ports-texts.ts";
import { publishedAfterAdd, publishedAfterAddBoth, publishedAfterEdit, publishedAfterRemove, sameEntry } from "./ports-view.ts";

/** What a port shares: an app of this computer or another device. */
export type PortSource = "this" | "device";

export interface PortLists {
  published: PublishedPortConfig[];
  devices: DevicePortConfig[];
}

type Audience = "all" | string[];
export type ListsResult = { changes: ConfigChanges; error?: undefined } | { error: string; changes?: undefined };

const PORT_MAX = 65535;
const OCTET_MAX = 255;

const octetOk = (octet: string): boolean => Number(octet) <= OCTET_MAX && String(Number(octet)) === octet;

/** The port of an address like `192.168.1.50:80`; `null` when it is not an IPv4 address with a port from 1 to 65535. */
export function devicePortOf(address: unknown): number | null {
  const found = /^((?:\d{1,3}\.){3}\d{1,3}):(\d{1,5})$/.exec(String(address ?? "").trim());
  if (!found || !found[1].split(".").every(octetOk)) return null;
  const port = Number(found[2]);
  return port >= 1 && port <= PORT_MAX ? port : null;
}

const isBlank = (value: unknown): boolean => String(value ?? "").trim() === "";
const protosOf = (proto: PortProto | "both"): PortProto[] => (proto === "both" ? ["tcp", "udp"] : [proto]);
const withoutEntry = <T extends { port: number; proto?: PortProto }>(list: T[], port: number, proto: PortProto): T[] => list.filter((p) => !sameEntry(port, proto)(p));

function publishedEntry(port: number, proto: PortProto, name: string, audience: Audience): PublishedPortConfig {
  return proto === "udp" ? { port, proto, name, for: audience } : { port, name, for: audience };
}

function deviceEntry(port: number, proto: PortProto, name: string, address: string, audience: Audience): DevicePortConfig {
  return { ...publishedEntry(port, proto, name, audience), address };
}

// The number is used when the other list has it over one of the protocols.
function takenIn(list: { port: number; proto?: PortProto }[], port: number, protos: PortProto[]): string {
  const proto = protos.find((p) => list.some(sameEntry(port, p)));
  return proto ? portsAlreadyPublishedText(port, proto) : "";
}

export interface NewPort {
  port: unknown;
  name: string;
  audience: Audience;
  proto: PortProto | "both";
  /** The address of the device, or `null` for a port of this computer. */
  address: string | null;
}

// The port of an empty field is the port of the device.
function newPortNumber(input: NewPort): number | null {
  if (input.address === null) return Number(input.port);
  return isBlank(input.port) ? devicePortOf(input.address) : Number(input.port);
}

function addedToDevices(lists: PortLists, input: NewPort, port: number, address: string): ListsResult {
  const res = input.proto === "both"
    ? publishedAfterAddBoth(lists.devices, port, input.name, input.audience)
    : publishedAfterAdd(lists.devices, port, input.name, input.audience, input.proto);
  if (!res.list) return { error: res.error };
  const added = res.list.slice(lists.devices.length).map((e) => deviceEntry(e.port, e.proto ?? "tcp", e.name, address, e.for));
  return { changes: { "ports.devices": lists.devices.concat(added) } };
}

function addedToPublished(lists: PortLists, input: NewPort, port: number): ListsResult {
  const res = input.proto === "both"
    ? publishedAfterAddBoth(lists.published, port, input.name, input.audience)
    : publishedAfterAdd(lists.published, port, input.name, input.audience, input.proto);
  return res.list ? { changes: { "ports.published": res.list } } : { error: res.error };
}

/** A new port of this computer goes to `ports.published`, a new device to `ports.devices`; the other list stays out of the request. */
export function listsAfterAdd(lists: PortLists, input: NewPort): ListsResult {
  const address = input.address === null ? null : input.address.trim();
  if (address !== null && devicePortOf(address) === null) return { error: PORTS_DEVICE_ERROR_ADDRESS };
  const port = newPortNumber({ ...input, address }) ?? 0;
  const clash = takenIn(address === null ? lists.devices : lists.published, port, protosOf(input.proto));
  if (clash) return { error: clash };
  return address === null ? addedToPublished(lists, input, port) : addedToDevices(lists, input, port, address);
}

export interface PortEdit {
  port: number;
  proto: PortProto;
  name: string;
  audience: Audience;
  /** The address of the device, or `null` for a port of this computer. */
  address: string | null;
}

function movedToPublished(lists: PortLists, e: PortEdit): ListsResult {
  return { changes: {
    "ports.devices": withoutEntry(lists.devices, e.port, e.proto),
    "ports.published": lists.published.concat([publishedEntry(e.port, e.proto, e.name, e.audience)]),
  } };
}

function movedToDevices(lists: PortLists, e: PortEdit, address: string): ListsResult {
  return { changes: {
    "ports.published": withoutEntry(lists.published, e.port, e.proto),
    "ports.devices": withoutEntry(lists.devices, e.port, e.proto).concat([deviceEntry(e.port, e.proto, e.name, address, e.audience)]),
  } };
}

function editedDevice(lists: PortLists, e: PortEdit, address: string): ListsResult {
  const same = sameEntry(e.port, e.proto);
  return { changes: { "ports.devices": lists.devices.map((d) => (same(d) ? { ...d, name: e.name, for: e.audience, address } : d)) } };
}

function editedPublished(lists: PortLists, e: PortEdit): ListsResult {
  const res = publishedAfterEdit(lists.published, e.port, e.name, e.audience, e.proto);
  return res.list ? { changes: { "ports.published": res.list } } : { error: res.error };
}

/** Name, "shared with" and address of a row. A change of the source moves the row to the other list: one request holds both lists. */
export function listsAfterEdit(lists: PortLists, e: PortEdit): ListsResult {
  // The node serves the `ports.published` row when both lists have the number.
  const wasPublished = lists.published.some(sameEntry(e.port, e.proto));
  const wasDevice = !wasPublished && lists.devices.some(sameEntry(e.port, e.proto));
  if (!wasDevice && !wasPublished) return { error: portsNotPublishedText(e.port, e.proto) };
  if (Array.isArray(e.audience) && e.audience.length === 0) return { error: PORTS_ADD_ERROR_NO_NODES };
  const address = e.address === null ? null : e.address.trim();
  if (address !== null && devicePortOf(address) === null) return { error: PORTS_DEVICE_ERROR_ADDRESS };
  if (address === null) return wasDevice ? movedToPublished(lists, e) : editedPublished(lists, e);
  return wasDevice ? editedDevice(lists, e, address) : movedToDevices(lists, e, address);
}

/** Every list that holds the number loses it, so nothing stays shared under it; a list without the number stays out of the request. */
export function listsAfterRemove(lists: PortLists, port: number, proto: PortProto): ConfigChanges {
  if (!lists.devices.some(sameEntry(port, proto))) return { "ports.published": publishedAfterRemove(lists.published, port, proto) };
  const devices = { "ports.devices": withoutEntry(lists.devices, port, proto) };
  if (!lists.published.some(sameEntry(port, proto))) return devices;
  return { ...devices, "ports.published": publishedAfterRemove(lists.published, port, proto) };
}
