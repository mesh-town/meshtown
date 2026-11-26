/* Texts of the one question of the setup wizard: what goes through the network, and the tiles that answer it. */

import { NET_NAME } from "../../common/words.ts";

export const WHAT_QUESTION = `What should go through ${NET_NAME}?`;
export const WHAT_BROWSER = "One browser";
export const WHAT_BROWSER_NOTE = "To try it out, or to leave the rest of the computer as it is.";
export const WHAT_PROXY = "Browsers and apps with a proxy setting (recommended)";
export const WHAT_PROXY_NOTE = "One address to paste into the system settings. No administrator rights.";
export const WHAT_TUNNEL = "Any app — VPN";
export const WHAT_TUNNEL_NOTE = "For apps that ignore proxy settings: games, messengers, the command line. Windows asks for administrator rights once.";
