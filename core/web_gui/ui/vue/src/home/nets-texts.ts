/* Home strings that appear with two or more towns. */

export const NETS_CARD_TITLE = "Your towns";
export const NETS_NO_CONNECTION = "no connection";
export const NETS_JUST_YOU = "only you";
export const NETS_EXIT_ALL = "(one exit for all your towns)";
export const NETS_EXIT_NONE_IN = "No member of this town offers an exit yet.";
export const NETS_EXIT_NO_NET = "Sites won't open: you're no longer in the town of the chosen exit. Choose an exit or \"Directly, without an exit\".";
export const NETS_EXIT_NOT_OFFERED = (name: string): string => `${name} no longer offers an exit, so sites won't open. Choose another exit or "Directly, without an exit".`;
export const NETS_DIRECT = "Sites open directly";

export const netsOnlineText = (online: number, total: number): string => `${online} of ${total} online`;
export const netsAdmittingTail = (n: number): string => ` · ${n} ${n === 1 ? "request" : "requests"} to confirm`;
export const netsChipText = (n: number, net: string): string => `${n} ${n === 1 ? "request" : "requests"} to confirm in ${net}`;
export const netsChipShort = (n: number, net: string): string => `${n} to confirm · ${net}`;

export const netsViaText = (peer: string, net: string): string => `Sites open through ${peer} (${net})`;
export const netsExitRemovedText = (peer: string, net: string): string => `${peer} is no longer in "${net}" — sites won’t open through it.`;
export const netsNoLinkText = (peer: string, net: string): string => `No connection to "${net}" — sites won’t open through ${peer}.`;
export const netsExitOfflineText = (peer: string, net: string): string => `${peer} (${net}) is offline — sites won't open until it's back.`;
