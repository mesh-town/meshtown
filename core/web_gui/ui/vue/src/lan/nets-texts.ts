/* Texts of the networks block, fixed wording. The words localhost, WAN, LAN and "interface" do not appear. */

import { NET_NAME } from "../common/words.ts";

export const NETS_TITLE = "Which local networks can connect";
export const NETS_SUB = "This applies to both the proxy and the settings page.";
export const NETS_TAG = "after restart";
export const AUTO_NOTE = NET_NAME + " now chooses the networks automatically.";
export const AUTO_BTN = "Return to automatic choice";
export const EMPTY_HINT = "Choose at least one network.";
export const SAVED_NOTE = "Saved. The change takes effect after " + NET_NAME + " restarts.";
export const ROUTER_RESTART_NOTE = "The page is not available for a few seconds. Then it opens again automatically.";

export const WARN_PROVIDER =
  "If you choose this network, any device on the network that this router is connected to can use the proxy without a password. Examples are the network of your main home router and the network of your internet provider. Choose it only if that network is also yours.";
export const HERE_NOTE = "You opened this page through this network, so you can't turn off access for it here. To do that, open the page from another network or from this computer.";

export const PAC_INTRO_ROUTER =
  "Enter this address once in the proxy settings of a phone or computer connected to the router. After that, the browser opens sites through " + NET_NAME + " automatically whenever you choose an exit. You don't need a password.";
export const LAN_HINT_MULTI = "Choose the address from the same network as the device.";
export const ROUTER_ONLY_TEXT = "Only the router itself can use the proxy. Phones and computers at home can't use it.";

export const DESC_SOCKS_ACCESS_NETS =
  "In local network mode, the proxy has no password. Any device on the networks you choose below can use it. The change takes effect after " + NET_NAME + " restarts.";

// Network names (`iface-title.ts`), summary lines and service messages.
export const NETS_IFACE_PROVIDER_HINT = "The router reaches the internet through this network";
export const NETS_IFACE_HOME_HINT = "Phones and computers connected to the router";
export const NETS_IFACE_VM_TITLE = "Network of virtual machines and containers";
export const NETS_IFACE_PROVIDER_TITLE = "Internet provider network";
export const NETS_IFACE_HOME_TITLE = "Home network";
export const NETS_IFACE_GUEST_TITLE = "Guest network";
export const NETS_IFACE_VPN_TITLE = "VPN connection";

export function netsIfaceOtherTitleText(name: string): string {
  return "Other network \"" + name + "\"";
}

export const NETS_LEGACY_LAN_HINT = "Choose an address from the same network as the device. Usually, the first three numbers are the same.";

export function netsSameAsProxyText(titles: string[]): string {
  return "From the same networks as the proxy: " + titles.join(", ") + ".";
}

export function netsClosedForText(titles: string[]): string {
  return " Closed for: " + titles.join(", ") + ".";
}

export const NETS_PROVIDER_CLOSED_AUTO = " " + NET_NAME + " closes the proxy to the internet provider network automatically.";
export const NETS_SUM_OPEN_FOR = "The proxy is open for:";
export const NETS_NO_STORE = "STORE_KEY not provided";
