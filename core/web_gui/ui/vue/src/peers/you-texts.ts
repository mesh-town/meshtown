/* The words of the "You in <network>" block on a network tab. `net` is the network name without quotes. */

import { forDevice } from "../common/device.ts";

export const youTitle = (net: string): string => `You in "${net}"`;
export const youNameLabel = (net: string): string => `Your name in "${net}"`;
export const YOU_NAME_PLACEHOLDER = "random name";
export const youNameHint = (net: string): string =>
  `Members of "${net}" see you by this name. Leave it empty for a random name. Members of your other networks don’t see it.`;
export const youSameName = (first: string): string => `Use the same name as in "${first}"`;
export const youExitLabel = (net: string): string => forDevice(`Let members of "${net}" open sites through this computer`);
export const youExitOff = (net: string): string => `Off: members of the network "${net}" can't open sites through your internet connection.`;
export const youLeaveHint = (net: string): string =>
  forDevice(`This computer leaves "${net}" permanently. Your other networks stay. To join again, you need a new invite.`);
export const YOU_LEAVE_BTN = "Leave network…";
