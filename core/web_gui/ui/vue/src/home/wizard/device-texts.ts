// Texts for connecting a phone or a computer through a router, and for an iPhone that has no router.

import type { OsId } from "../browser/browser-setup.ts";
import { NET_NAME } from "../../common/words.ts";
import { SETTINGS_SOCKS_LOCALNET, SETTINGS_TITLE_SOCKS_ACCESS } from "../../settings/settings-texts.ts";

export const DEVICE_LABELS: Record<OsId, string> = {
  mac: "a Mac",
  windows: "a Windows computer",
  linux: "a Linux computer",
  android: "an Android phone",
  ios: "an iPhone or iPad",
};

export const ROUTER_GUIDE_TITLE = (label: string): string => `Connect ${label} to the router`;

export const SITE_DEVICES_URL = "https://mesh-town.github.io/install/openwrt/#devices";
export const IOS_ROUTER_LINK = "Router setup guide";

export const IOS_WIFI_STEPS: string[] = [
  "On the iPhone or iPad, open \"Settings\" → \"Wi‑Fi\". Tap ⓘ next to the connected Wi‑Fi network.",
  "At the bottom, tap \"Configure Proxy\". Choose \"Automatic\".",
  "Paste the address into the \"URL\" field. Tap \"Save\".",
];

export const ANDROID_WIFI_STEPS: string[] = [
  "On the phone, open the Wi‑Fi settings. Tap the gear next to the connected Wi‑Fi network.",
  "Tap \"Edit\" or \"Advanced\". Set \"Proxy\" to \"Proxy Auto-Config\". Paste the address into \"PAC URL\".",
  "Tap \"Save\".",
];

export const WIFI_ONLY_SMALL = "The setting works only on this Wi‑Fi network. On mobile data and other networks, the phone opens sites directly.";
export const ANDROID_APP_SMALL = `To use ${NET_NAME} away from home too, install the ${NET_NAME} app instead. In the app, join the town with an invite.`;

export const IOS_VIA_COMPUTER = `This computer shares its proxy with the local network. Connect the iPhone or iPad to the same Wi‑Fi. Enter this address in its Wi‑Fi settings. Keep this computer on while the iPhone or iPad uses ${NET_NAME}.`;
export const IOS_ROUTER_ITEM = `Install ${NET_NAME} on your router (OpenWrt or Keenetic) and connect the iPhone to it:`;
export const IOS_SHARE_ITEM = `Or share this computer's proxy. In "Settings", set "${SETTINGS_TITLE_SOCKS_ACCESS}" to "${SETTINGS_SOCKS_LOCALNET}". Restart ${NET_NAME}. This step then shows the address for the iPhone.`;
