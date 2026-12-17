/* Texts of the "Phones" card in Settings. */

import { NET_NAME } from "../common/words.ts";

export const PHONES_TITLE = "Phones";
export const PHONES_INTRO = "A phone can open sites through " + NET_NAME + ", also on mobile data. The phone needs the free Hiddify app.";
export const PHONES_OFF = "Phone access is off. Turn on “Phone access” in “Advanced”, save, and restart " + NET_NAME + ".";
export const PHONES_PUBLIC = "Phones can reach " + NET_NAME + " only if it has a public address.";
export const PHONES_SOCKS_OFF = "Turn on “Browser proxy” in “Advanced” and save. Without it, phones cannot open sites.";
export const PHONES_NO_ADDRESS = "Type “Address for phones” in “Advanced” and save. Without it, the page cannot make a QR code.";
export const PHONES_REMOVED = "The phone loses access within half a minute.";
export const PHONES_KEY_FILE = "The phone list file is broken. " + NET_NAME + " uses the list from before the change.";
export const PHONES_EMPTY = "No phones yet.";
export const PHONES_LOADING = "Loading the phone list…";
export const PHONES_NAME_LABEL = "Phone name";
export const PHONES_NAME_PLACEHOLDER = "My phone";
export const PHONES_ADD = "Add phone";
export const PHONES_SHOW_QR = "Show QR code";
export const PHONES_REMOVE = "Remove";
export const PHONES_TOWN_ACCESS = "Town access";
export const PHONES_TOWN_HINT = "With town access, this phone opens members' sites and shared ports, like this computer. This page and this computer's local network stay closed.";
export const PHONES_DIALOG_TITLE = "Connect the phone";
export const PHONES_STEPS = [
  "Install Hiddify from the App Store or Google Play.",
  "In Hiddify, tap + and scan this QR code.",
  "Tap the connect button.",
] as const;
export const PHONES_COPY = "Copy link";
export const PHONES_COPIED = "Link copied.";
export const PHONES_COPY_FAILED = "Could not copy the link.";
export const PHONES_CLOSE = "Close";
export const PHONES_QR_ALT = "QR code for the phone";
export const PHONES_NAME_MAX = 32;
