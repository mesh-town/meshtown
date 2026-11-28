/* Texts of the "Send exit traffic through" field of the device block. */

import { forDevice } from "../common/device.ts";

export const EXIT_IFACE_LABEL = "Send exit traffic through";
export const EXIT_IFACE_ANY = "Any connection (system default)";
export const EXIT_IFACE_NOT_FOUND_SUFFIX = " (not found)";
export const exitIfaceHint = (): string =>
  forDevice("Choose a VPN interface. Sites opened through this computer then go only through that VPN. If the VPN disconnects, those sites stop opening. They do not use your regular internet connection.");

export const exitIfaceMissing = (name: string): string => forDevice(`${name} is not on this computer — Mesh Town refuses exit connections`);
export const exitIfaceDown = (name: string): string => `${name} is disconnected — Mesh Town refuses exit connections`;
export const exitIfaceUnsupported = (): string => "This system can't send exit traffic through one chosen interface — Mesh Town refuses exit connections";
