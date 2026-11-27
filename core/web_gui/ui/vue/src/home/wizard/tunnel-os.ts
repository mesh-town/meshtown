/* The systems whose pages may offer the VPN. */

import type { OsId } from "../browser-setup.ts";

/** Windows and macOS. */
export const tunnelOs = (os: OsId): boolean => os === "windows" || os === "mac";
