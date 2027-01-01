/* Menu labels and dialog texts of a managed town. */

import { forDevice } from "../common/device.ts";
import { NET_NAME } from "../common/words.ts";

export const MENU_MAKE_ADMIN = "Make admin";
export const MENU_MAKE_MEMBER = "Make regular member";
export const MENU_GIVE_UP = "Stop being an admin";
export const MENU_REMOVE = "Remove from town…";
export const MENU_REMOVE_ADMINS_ONLY = "Remove from town (admins only)";
export const MENU_DELETE_NETWORK = "Delete town for everyone…";
export const TITLE_ADMINS_ONLY = "Only admins can do this";
export const TITLE_CREATOR = "The town creator stays an admin";
export const TITLE_ONLY_ADMIN = "Make another member an admin first";

export const makeAdminTitle = (name: string, net: string): string => "Make " + name + ' an admin of "' + net + '"?';
export const makeAdminBody = (name: string): string =>
  name + " will be able to invite and remove members, make others admins and delete the town.";
export const giveUpTitle = (net: string): string => 'Stop being an admin of "' + net + '"?';
export const GIVE_UP_BODY = "You stay a member. Only another admin can make you an admin again.";
export const removeTitle = (name: string, net: string): string => "Remove " + name + ' from "' + net + '"?';
export const removeBody = (name: string): string =>
  NET_NAME + " disconnects " + name + " from all members right away. To join again, " + name + " needs a new invite from an admin.";
export const deleteNetTitle = (net: string): string => "Delete \"" + net + "\" for everyone?";
export const deleteNetBody = (members: number, net: string): string =>
  "All members (" + members + ') leave "' + net + '"' + forDevice(", including this computer. You can't undo this. To connect again, someone must create a new town and invite everyone.");
export const deleteNetExitLine = (exit: string): string =>
  "Your exit " + exit + " is in this town. After the town is deleted, sites will open directly until you choose another exit.";
export const DELETE_NET_FIELD = "Type the town name to confirm";
export const lastAdminTitle = (net: string): string => "You're the only admin of \"" + net + '"';
export const LAST_ADMIN_BODY =
  "If you leave, nobody can invite or remove members there. Make another member an admin first, or delete the town for everyone.";
export const leaveCreatorLine = (): string => forDevice(
  "You created this town, and nobody can take your place. The other admins can still invite and remove members, but only your computer confirms the removal of an admin. If you come back, you join as a regular member.",
);
