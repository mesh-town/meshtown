/* Texts of the "Connection for exit traffic" field of the device block. */

import { forDevice } from "../common/device.ts";

export const EXIT_IFACE_LABEL = "Connection for exit traffic";
export const EXIT_IFACE_ANY = "Any connection (system default)";
export const EXIT_IFACE_NOT_FOUND_SUFFIX = " (not found)";
export const exitIfaceHint = (): string =>
  forDevice("Members who use this computer as their exit open sites through this connection. Usually keep \"Any connection\". If you choose one connection, these sites go only through it. If it disconnects, these sites stop opening.");

export const exitIfaceMissing = (name: string): string => forDevice(`${name} is not on this computer — Mesh Town refuses exit connections`);
export const exitIfaceDown = (name: string): string => `${name} is disconnected — Mesh Town refuses exit connections`;
export const exitIfaceUnsupported = (): string => "This system can't send exit traffic through one chosen interface — Mesh Town refuses exit connections";
