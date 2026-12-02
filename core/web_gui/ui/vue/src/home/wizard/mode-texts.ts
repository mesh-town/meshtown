/* Texts of the one question of the setup wizard: what goes through the network, and the tiles that answer it. */

import { NET_NAME } from "../../common/words.ts";

export const WHAT_QUESTION = `How to use ${NET_NAME}`;
export const WHAT_BROWSER = "In one browser";
export const WHAT_BROWSER_NOTE = "For Firefox and browsers based on it. Other browsers use the system setting, so choose \"In all apps\" for them.";
export const WHAT_PROXY = "In all apps";
export const WHAT_PROXY_NOTE = "One setup address to paste into the system settings.";
export const WHAT_TUNNEL = "As a virtual network";
export const WHAT_TUNNEL_NOTE = "For apps that ignore proxy settings: games, messaging apps, command-line tools.";
export const WHAT_TUNNEL_ADMIN = "Administrator rights required.";

export const WHAT_DETAILS_LABEL = "Details";
export const WHAT_DETAILS_MORE = "Which mode to choose";
export const WHICH_MODE_URL = "https://github.com/mesh-town/meshtown/blob/main/docs/USAGE.md#which-mode-to-choose";
const WHAT_DETAILS_NO_ADDRESS = "the local proxy";
const WHAT_DETAILS: Record<"browser" | "proxy" | "tunnel", string> = {
  browser: "Firefox gets the setup address (a PAC file) or {addr}, SOCKS5. Nothing changes in the system. Other browsers use the system setting: choose \"In all apps\" for them.",
  proxy: `The setup address is a PAC file that ${NET_NAME} provides. It tells apps to use {addr} (SOCKS5 and HTTP). Only apps that use the system proxy follow it. Games, some messaging apps and command-line tools connect directly. Only TCP traffic goes through ${NET_NAME}.`,
  tunnel: `A system service adds a virtual network adapter. It sends the traffic of the chosen apps to ${NET_NAME}: all TCP ports, UDP and DNS. ${NET_NAME} finds the apps by program name (.exe on Windows, .app on macOS). Other apps connect directly. The virtual network does not start while another VPN is on: a computer can use only one VPN at a time.`,
};

/** The longer explanation under the chosen tile; `listen` is the local proxy address like `127.0.0.1:1080`. */
export function whatDetailsText(what: "browser" | "proxy" | "tunnel", listen: string | null | undefined): string {
  const named = what === "browser" ? "the proxy" : "the local proxy";
  const addr = listen ? `${named} ${listen}` : WHAT_DETAILS_NO_ADDRESS;
  return WHAT_DETAILS[what].replace("{addr}", addr);
}
