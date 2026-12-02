/* The words of the "You in <town>" block on a town tab. `net` is the town name without quotes. */

import { forDevice } from "../common/device.ts";

export const youTitle = (net: string): string => forDevice(`This computer in "${net}"`);
export const youNameLabel = (net: string): string => forDevice(`This computer's name in "${net}"`);
export const YOU_NAME_PLACEHOLDER = "random name";
export const youNameHint = (net: string): string =>
  `Members of "${net}" see you by this name. Leave it empty for a random name. Members of your other towns don’t see it.`;
export const youSameName = (first: string): string => `Use the same name as in "${first}"`;
export const youExitLabel = (net: string): string => forDevice(`Let members of "${net}" open sites through this computer`);
export const youLeaveHint = (net: string): string =>
  forDevice(`This computer leaves "${net}" permanently. Your other towns stay. To join again, you need a new invite.`);
export const YOU_DELETE_NOTE = "Only admins can do this. You can't undo it.";
export const YOU_LEAVE_BTN = "Leave town…";
