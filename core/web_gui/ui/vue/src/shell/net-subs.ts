/* Sub-tabs of a network tab in "Networks": the type, their order, the address tail and the phone app's subset. */

import { deviceText } from "../common/device.ts";
import { NET_SUB_DEVICE, NET_SUB_MEMBERS, NET_SUB_SERVICES } from "../peers/peers-texts.ts";

export type NetSub = "members" | "services" | "device";

export const NET_SUBS: NetSub[] = ["members", "services", "device"];

const LABELS: Record<NetSub, string> = { members: NET_SUB_MEMBERS, services: NET_SUB_SERVICES, device: NET_SUB_DEVICE };

// Sub-tabs the phone app does not show (none now).
const APP_HIDDEN: NetSub[] = [];

export const netSubViews = (inApp: boolean): { id: NetSub; label: string }[] =>
  NET_SUBS.filter((id) => !(inApp && APP_HIDDEN.includes(id))).map((id) => ({ id, label: deviceText(LABELS[id], inApp) }));

const SUB_TAIL = /^peers\/(?:main|[a-z2-7]{6})\/(members|services|device)$/;

// The sub-tab named by the address hash: `#peers/<tab>/<sub>`; anything else — "members".
export function peersSub(hash: string | null | undefined): NetSub {
  const h = (hash || "").replace(/^#/, "");
  const m = SUB_TAIL.exec(h);
  return m ? (m[1] as NetSub) : "members";
}

// The sub-tab to show: one the phone app hides gives way to "members".
export const pickNetSub = (wanted: NetSub, inApp: boolean): NetSub => (inApp && APP_HIDDEN.includes(wanted) ? "members" : wanted);
