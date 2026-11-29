/* Texts of the "Join or create another town" form and of the banners shown after a town is added. */

import { forDevice } from "../common/device.ts";
import { HOME_CREATE_BTN, HOME_CREATE_LABEL, HOME_INVITE_BTN } from "./home-card-texts.ts";

/** The most networks the node holds at once. */
export const MAX_NETS = 8;

export const ADD_NET_TITLE = "Join or create another town";
export const ADD_NET_LINK = "Join or create another town";
export const ADD_NET_TAB_JOIN = "Join";
export const ADD_NET_TAB_CREATE = "Create";
export const ADD_NET_TABS_LABEL = "Join or create";
export const ADD_NET_CREATE_LABEL = HOME_CREATE_LABEL;
export const ADD_NET_CREATE_PLACEHOLDER = "for example, family";
export const ADD_NET_BTN = "Add town";
export const ADD_NET_CREATE_BTN = HOME_CREATE_BTN;
export const ADD_NET_CANCEL = "Cancel";
export const ADD_NET_WAITING = "Joining the town…";
export const ADD_NET_WAITING_SUB = "This takes up to a minute. Your other towns keep working.";
export const JOIN_NO_ANSWER = "No answer yet. The members listed in the invite may be offline.";
export const JOIN_CANCEL_BTN = "Cancel";
/** The button of a refused join: it gives the slot back. */
export const JOIN_BACK_BTN = "Back";
export const JOIN_CANCEL_FAILED = "Couldn't cancel — try again.";
/** How long a join waits before the page says nobody has answered. */
export const JOIN_NO_ANSWER_MS = 60_000;
export const ADD_NET_LIMIT = (): string => forDevice(`This invite is for a new town, and this computer is already in ${MAX_NETS} towns. Leave a town. Then paste the invite again.`);
export const ADD_NET_BUSY = "Adding…";
export const ADD_NET_ACTION = "add the town";
export const BANNER_OK = "OK";

export const duplicateText = (net: string): string => `You're already in "${net}" — this invite isn't needed. Keep it for someone else.`;
export const openNetText = (net: string): string => `Open "${net}"`;

// 'You stay in "a".' · '"a" and "b"' · '"a", "b" and "c"'.
export function stayText(names: string[]): string {
  const quoted = names.map((n) => `"${n}"`);
  const last = quoted.pop();
  const list = last === undefined ? "" : quoted.length === 0 ? last : `${quoted.join(", ")} and ${last}`;
  return `You stay in ${list}. The new town gets its own tab in Towns.`;
}

/** `via` — the exit the computer keeps using, when it is not direct: the member and the network it is in.
 * `admins` — the display names of the admins of the network (absent while they are not known). */
export function joinedBanner(net: string, via: { peer: string; net: string } | null, admins?: string[]): string {
  const managed = admins && admins.length > 0 ? ` Only admins invite and remove members here. Admins: ${admins.join(", ")}.` : "";
  const base = `You joined "${net}".${managed}`;
  return via ? `${base} Your exit hasn't changed: sites still open through ${via.peer} (${via.net}).` : base;
}

const NOBODY_YET = (net: string): string => `Nobody else is here yet. To add a member to "${net}", click "${HOME_INVITE_BTN}".`;

/** The banner after creating a network: the creator is its admin and should name a second one. */
export function createdBanner(net: string): string {
  return `You created "${net}" and you're its admin. ${NOBODY_YET(net)} When someone joins, make a second member an admin (⋯ → Make admin). Nobody can manage a town that has no admin.`;
}
