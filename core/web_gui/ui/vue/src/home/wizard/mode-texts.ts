/* Texts of the one question of the setup wizard: what goes through the network, and the tiles that answer it. */

import { NET_NAME } from "../../common/words.ts";

export const WHAT_QUESTION = `What should go through ${NET_NAME}?`;
export const WHAT_BROWSER = "One browser";
export const WHAT_BROWSER_NOTE = "To try it out, or to leave the rest of the computer as it is.";
export const WHAT_PROXY = "Browsers and apps with a proxy setting (recommended)";
export const WHAT_PROXY_NOTE = "One address to paste into the system settings. No administrator rights.";
export const WHAT_TUNNEL = "Any app — VPN";
export const WHAT_TUNNEL_NOTE_RUNNING = "For apps that ignore proxy settings: games, messengers, the command line.";
export const WHAT_TUNNEL_NOTE = WHAT_TUNNEL_NOTE_RUNNING + " The system asks for administrator rights once.";

export const WHAT_DETAILS_LABEL = "Details";
export const WHAT_DETAILS_MORE = "Which mode to choose";
export const WHICH_MODE_URL = "https://github.com/mesh-town/meshtown/blob/main/docs/USAGE.md#which-mode-to-choose";
const WHAT_DETAILS_NO_ADDRESS = "the local proxy";
const WHAT_DETAILS: Record<"browser" | "proxy" | "tunnel", string> = {
  browser: "The browser gets the setup address (a PAC file) or {addr}, SOCKS5. Nothing changes in the system.",
  proxy: `The setup address is a PAC file served by ${NET_NAME}; it points to {addr} (SOCKS5 and HTTP). Only apps that read the system proxy follow it; games, some messengers and command-line tools connect directly. TCP only.`,
  tunnel: `A system service adds a virtual network adapter and sends the chosen apps to ${NET_NAME}: all TCP ports, UDP and name lookups. Apps are matched by program name (.exe on Windows, .app on macOS); the rest connect directly. Does not start while another VPN is on. One VPN per computer.`,
};

/** The longer explanation under the chosen tile; `listen` is the local proxy address like `127.0.0.1:1080`. */
export function whatDetailsText(what: "browser" | "proxy" | "tunnel", listen: string | null | undefined): string {
  const named = what === "browser" ? "the proxy" : "the local proxy";
  const addr = listen ? `${named} ${listen}` : WHAT_DETAILS_NO_ADDRESS;
  return WHAT_DETAILS[what].replace("{addr}", addr);
}
