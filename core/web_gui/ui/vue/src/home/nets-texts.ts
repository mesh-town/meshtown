/* Home strings that appear with two or more towns. */

import { EXIT_DOWN_TAIL, EXIT_DOWN_TAIL_STRICT } from "../common/words.ts";

export const NETS_CARD_TITLE = "Your towns";
export const NETS_NO_CONNECTION = "no connection";
export const NETS_EXIT_ALL = "(one exit for all your towns)";
export const NETS_EXIT_NONE_IN = "No member of this town offers an exit yet.";
const NETS_EXIT_CHOOSE = "Choose an exit or \"Directly, without an exit\".";
export const netsExitNoNetText = (strict: boolean): string =>
  (strict ? "Sites won't open" : "Sites open directly") + ": you're no longer in the town of the chosen exit. " + NETS_EXIT_CHOOSE;
export const netsExitNotOfferedText = (name: string, strict: boolean): string =>
  `${name} no longer offers an exit, so sites ${strict ? "won't open" : "open directly"}. Choose another exit or "Directly, without an exit".`;
export const NETS_DIRECT = "Sites open directly";

export const netsAdmittingTail = (n: number): string => ` · ${n} ${n === 1 ? "request" : "requests"} to confirm`;
export const netsChipText = (n: number, net: string): string => `${n} ${n === 1 ? "request" : "requests"} to confirm in ${net}`;
export const netsChipShort = (n: number, net: string): string => `${n} to confirm · ${net}`;

export const netsViaText = (peer: string, net: string): string => `Sites open through ${peer} (${net})`;
export const netsExitRemovedText = (peer: string, net: string): string => `${peer} is no longer in "${net}" — sites won’t open through it.`;
export const netsNoLinkText = (peer: string, net: string): string => `No connection to "${net}" — sites won’t open through ${peer}.`;
export const netsExitOfflineText = (peer: string, net: string, strict: boolean): string =>
  `${peer} (${net}) is offline — ` + (strict ? EXIT_DOWN_TAIL_STRICT + " until it's back" : EXIT_DOWN_TAIL) + ".";
