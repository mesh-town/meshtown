/* The desktop window asks the tray for a new sign-in link: `signin <page section>`. The tray answers by loading the page
 * again. The window is the page with `MeshTownApp/Desktop` in the user agent and an `ipc` object. A person who signed out
 * is not asked for: the mark lives in `sessionStorage` until a token arrives in the address or a password sign-in. */

import { pageUserAgent } from "../home/browser/browser-setup.ts";

const SIGNED_OUT_KEY = "meshtown.signed-out";
// The section the tray accepts; anything else is not sent.
const SECTION = /^#[A-Za-z0-9/_-]{1,64}$/;

interface WindowIpc {
  postMessage: (message: string) => void;
}

// The desktop window injects it into the page.
declare const ipc: WindowIpc | undefined;

function windowIpc(): WindowIpc | null {
  if (!pageUserAgent().includes("MeshTownApp/Desktop") || typeof ipc === "undefined") return null;
  return ipc ?? null;
}

function signedOut(): boolean {
  try {
    return sessionStorage.getItem(SIGNED_OUT_KEY) !== null;
  } catch (err) {
    return false;
  }
}

export function markSignedOut(): void {
  try {
    sessionStorage.setItem(SIGNED_OUT_KEY, "1");
  } catch (err) {
    // storage unavailable — the window may sign in again
  }
}

export function clearSignedOut(): void {
  try {
    sessionStorage.removeItem(SIGNED_OUT_KEY);
  } catch (err) {
    // storage unavailable — there is no mark
  }
}

// `true` — the request has left; the window loads the page again soon.
export function askWindow(): boolean {
  const ipc = windowIpc();
  if (!ipc || signedOut()) return false;
  ipc.postMessage(SECTION.test(location.hash) ? "signin " + location.hash : "signin");
  return true;
}
