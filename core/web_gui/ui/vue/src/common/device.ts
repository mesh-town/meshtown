/* Texts that name the device: inside the Android app the page runs on a phone, so "computer" reads "phone". */

import { inAppPage } from "../home/browser/browser-setup.ts";

/** The text for a phone when `inApp` is true, else the text as is. */
export const deviceText = (text: string, inApp: boolean): string => (inApp ? text.replace(/\bcomputer\b/g, "phone") : text);

/** The text for the current device; call it inside a function, so the choice is made on every call. */
export function forDevice(text: string): string {
  return deviceText(text, inAppPage());
}
