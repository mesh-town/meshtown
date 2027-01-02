// Texts of the "Shared ports" section: shared ports, town ports, form captions and errors.

import { forDevice } from "../common/device.ts";

export const PORTS_ADD_ERROR_RANGE = "A port is a number from 1 to 65535.";
export const PORTS_ADD_ERROR_NO_NODES = "Choose at least one member.";
export const PORTS_EMPTY_OWN = "— nothing shared";
export const PORTS_EMPTY_NET = "— no member who is online has shared ports with you";

export const PORTS_OPENING = "opening…";
export const PORTS_STATUS_OK = "an app answered";
export const PORTS_STATUS_REFUSED = "no app answered";
export const PORTS_STATUS_UNKNOWN = "not checked yet";

export const PORTS_STATUS_DEVICE_OK = "the device answered";
export const PORTS_STATUS_DEVICE_REFUSED = "the device did not answer";

export const PORTS_SOURCE_LABEL = "Share from";
export const PORTS_SOURCE_THIS = "This computer";
export const PORTS_SOURCE_DEVICE = "Another device";
export const PORTS_DEVICE_LABEL = "Device address";
export const PORTS_DEVICE_PLACEHOLDER = "192.168.1.50:80";
export const PORTS_DEVICE_HINT = "Use the address of a device on your local network or on another VPN of this computer.";
export const PORTS_DEVICE_ERROR_ADDRESS = "Write an IPv4 address and a port, for example 192.168.1.50:80.";

export const PORTS_PROTO_LABEL = "protocol";
export const PORTS_PROTO_TCP = "TCP";
export const PORTS_PROTO_UDP = "UDP";
export const PORTS_PROTO_BOTH = "TCP+UDP";
export const PORTS_STATUS_UDP = "not checked for UDP";

const portPhrase = (port: number, proto: "tcp" | "udp"): string => (proto === "udp" ? "UDP port " : "Port ") + port;

export function portsAlreadyPublishedText(port: number, proto: "tcp" | "udp" = "tcp"): string {
  return portPhrase(port, proto) + " is already shared.";
}

export function portsNotPublishedText(port: number, proto: "tcp" | "udp" = "tcp"): string {
  return portPhrase(port, proto) + " is not shared.";
}

export const PORTS_LAST_ERROR_TEXT = {
  offline: "The member is offline",
  not_opened: "The member has not shared this port with you",
  no_service: "No app accepts connections on the member's port",
  timed_out: "The member did not answer in time",
  failed: "Couldn't reach the member's port",
} as const;

export const PORTS_AUDIENCE_ALL = "all members";
export const PORTS_AUDIENCE_NOBODY = "nobody";

export function portsBindFailedText(local: number): string {
  return "port " + local + " is busy — choose another number";
}

export const PORTS_OFFLINE = "offline";
export const PORTS_ONLINE = "online";

export function portsOpenErrorText(error: string): string {
  return "Couldn't open: " + error;
}

export function portsNodeLabelText(node: string): string {
  return "member " + node;
}

export const PORTS_NO_STORE = "PortsSection: store not provided (STORE_KEY)";
export const PORTS_MINE_TITLE = "Ports I share";
export const PORTS_NET_TITLE = "Ports shared with you";
export const PORTS_COL_PORT = "Port";
export const PORTS_COL_NAME = "Name";
export const PORTS_COL_BROWSER = "In the browser";
export const PORTS_COL_PROGRAMS = "In other apps";
export const PORTS_COL_AUDIENCE = "Shared with";
export const PORTS_COL_STATUS = "Last check";
export const PORTS_COL_PEER = "Member";
export const PORTS_MINE_HINT = "Share a port of an app that runs on this computer (address 127.0.0.1). You can also share a port of another device: choose \"Another device\" and write its address. All members, or only the members you choose, can see and open it. The app or the device sees their connections as coming from this computer. Nobody else can see or open it. To change the name, the address or \"Shared with\", click \"Edit\".";
export const PORTS_LEAD = "Members can share a program on their computer, for example a web page or a file server. Open it here. Members can also share the name of a site: when you use it, all programs on this device open the site through the member.";
export const PORTS_LEAD_SUMMARY = "What are shared ports?";
export const PORTS_NET_DETAILS = "Details";
export const PORTS_NET_HINTS = [
  "Click an address to open it in this browser. It works in a browser set up to use Mesh Town (see the Home tab). Type addresses with http:// at the start, or the browser may search the web instead.",
  "Mesh Town can't explain errors on https:// addresses: if one doesn't open, the browser shows its own error. To see why, open the same address with http:// at the start and :443 at the end — for example, http://home-openwrt.meshtown:443.",
  "For other apps, for example an SSH or file-sharing client, click “Open on this computer”. The port becomes available at 127.0.0.1. By default its number is the member's port plus 2000 (80 → 2080).",
];
// The phone app opens an address in the browser of the phone and has no "Open on this computer".
export const PORTS_NET_HINTS_APP = [
  "Tap an address to open it in the browser of this phone. It works while Mesh Town is connected. Type addresses with http:// at the start, or the browser may search the web instead.",
  PORTS_NET_HINTS[1],
  "In other apps, for example an SSH client, type the member's name and the port from the address.",
];
export const PORTS_NO_BROWSER_HINT = "This browser doesn't use Mesh Town yet, so these links don't open.";
export const PORTS_NO_BROWSER_LINK = "Connect this browser on the \"Home\" tab.";
export const PORTS_SAME_NAME_HINT = "Some members have the same name, so their addresses end with the first characters of the member's id.";
export const PORTS_SAME_NAME_TITLE = "Another member has the same name, so this address ends with the first characters of this member's id.";
export const PORTS_NOT_FOR_BROWSER = "not for the browser";
export const PORTS_NOT_FOR_BROWSER_TITLE = "Browsers don't open this port. Use “Open on this computer” and an app for it.";
export const PORTS_COPY = "Copy";
export const PORTS_COPIED = "Copied";

export function portsCopyAddressLabel(address: string): string {
  return "Copy address " + address;
}

export const PORTS_AUDIENCE_LABEL = "Shared with";
export const PORTS_AUDIENCE_PICK_ALL = "All members";
export const PORTS_AUDIENCE_PICK_NODES = "Selected members";
export const PORTS_NO_PEERS = "There are no other members in the town yet";

export const PORTS_CHANGE_NUMBER = "Change port number";
export const portsChangeHintText = (): string => forDevice("New port number on this computer");
export const PORTS_LOCAL_PORT_LABEL = "port number on this computer";

export function portsLocalAddress(local: number): string {
  return "127.0.0.1:" + local;
}

export const PORTS_LOCAL_PORT_TITLE = "port number on this computer";
export const PORTS_OPEN = "Open on this computer";
export const PORTS_OPEN_TITLE = "Make this port available at 127.0.0.1 for apps other than the browser";
export const PORTS_CLOSE = "Close";
export const PORTS_OPENED = "open";
export const PORTS_EDIT = "Edit";
export const PORTS_UNPUBLISH = "Stop sharing";

export function portsEditTitleText(port: number, proto: "tcp" | "udp" = "tcp"): string {
  return proto === "udp" ? "Edit UDP port " + port : "Edit port " + port;
}

export const PORTS_NAME_PLACEHOLDER = "name (optional)";
export const PORTS_SAVE = "Save";
export const PORTS_CANCEL = "Cancel";
export const PORTS_PORT_PLACEHOLDER = "port";
export const PORTS_PUBLISH = "Share port";

export function portsLocalUsedText(local: number, by: string): string {
  return "Port " + local + " is already used by " + by;
}

export function portsLocalOwnerText(peer: string, net: string | null): string {
  return net ? peer + " (" + net + ")" : peer;
}

// The warning of the share-port form about a port of the node itself.
export const PORTS_OWN_WARNING = {
  page: "This is the port of the Mesh Town page. Members can then open the page as if they were on this computer.",
  proxy: "This is the port of the Mesh Town proxy. Members can then use the proxy as if they were programs on this computer.",
};
