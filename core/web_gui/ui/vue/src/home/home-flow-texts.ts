/* Texts of the Home logic (`.ts`): browser connection steps, the exit list, actions and the status panel,
 * invite, joining a town, join progress, the member ring. */

import { forDevice } from "../common/device.ts";
import { NET_NAME } from "../common/words.ts";

// Shared connection words (the exit list, the status panel)
export const HOME_LINK_ONLINE = "online";
export const HOME_LINK_OFFLINE = "offline";
export const HOME_EXIT_NOT_OFFERED = "not an exit";
export const HOME_EXIT_OVERLOADED = " · overloaded";
export const HOME_LINK_RELAY = "through another member";
export const HOME_LINK_SLOWER = "slower route";
export const rttMsText = (ms: number): string => ms + " ms";

// browser-setup.ts
export const HOME_BROWSER_WARN = "This setting applies to the whole computer. Other apps that use it will also go through " + NET_NAME + ".";
export const HOME_SAFARI_ONLY_MAC = "Safari exists only on macOS. Choose another browser here — Firefox is the most reliable.";
export const HOME_STEP_HOST = "Server address:";
export const HOME_STEP_SOCKS_HOST = "SOCKS host:";
export const HOME_STEP_PORT = "Port:";
export const HOME_FF_OPEN = "In Firefox \"Settings\", search for proxy. Click \"Advanced settings\" → \"Configure proxy\" (in older versions, \"Settings…\").";
export const HOME_FF_MANUAL = "Choose \"Manual proxy configuration\".";
export const HOME_FF_SOCKS5 = "Select \"SOCKS v5\".";
export const HOME_FF_DNS = "Select \"Proxy DNS when using SOCKS v5\". Click \"OK\".";
export const HOME_MAC_OPEN = "Open \"System Settings\" → \"Network\" and choose your connection.";
export const HOME_MAC_DETAILS = "Click \"Details…\". Open \"Proxies\".";
export const HOME_MAC_SOCKS = "Turn on \"SOCKS proxy\".";
export const HOME_MAC_OK = "Click \"OK\".";
export const HOME_WIN_OPEN = "Open \"Settings\" → \"Network & Internet\" → \"Proxy\".";
export const HOME_WIN_MANUAL = "Under \"Manual proxy setup\", click \"Set up\". Turn on \"Use a proxy server\".";
export const HOME_WIN_FILL = "Enter:";
export const HOME_WIN_SAVE = "Click \"Save\". Chrome, Edge and other apps will go through " + NET_NAME +
  "; Firefox uses its own settings (the \"Firefox\" tab).";
export const HOME_LINUX_OPEN = "Open your system's network settings (in GNOME: \"Settings\" → \"Network\" → \"Network Proxy\").";
export const HOME_LINUX_MANUAL = "Choose manual configuration. Enter the values in \"SOCKS\".";

// exit-list.ts, home-view.ts
export const HOME_WAIT_STARTING = NET_NAME + " is starting…";
export const HOME_WAIT_STOPPING = NET_NAME + " is stopping…";
export const HOME_DIRECT_PICK = "Sites that don't open directly may open when you choose a member below.";
export const HOME_DIRECT_NONE = "No member offers their connection as an exit yet.";
export const HOME_EXIT_CHOSEN_FALLBACK = "the chosen member";
export const HOME_EXITS_OFFLINE = "The chosen members are offline";
export const HOME_EXITS_NOT_OFFERED = "The chosen members no longer offer an exit";
export const offlinePeerText = (label: string): string => label + " is offline";
export const notOfferedPeerText = (label: string): string => label + " no longer offers an exit";
export const HOME_PROXY_OFF_PANEL = "The browser proxy is off. The browser opens sites without " + NET_NAME + ".";

// home-actions.ts
export const HOME_SAVED = "Saved";
export const HOME_EMPTY_FIND = "Enter a site address, for example example.com";
export const HOME_FIND_ACTION = "check the site";
export const HOME_KIND_ADDR = "address";
export const HOME_KIND_PORT = "port";
export const HOME_KIND_LAN = "address for other devices";
export const clipboardFallbackText = (kindWord: string): string =>
  "Couldn't copy. Select the " + kindWord + " in the step, then copy it by hand.";

// invite-actions.ts
export const HOME_INVITE_UNAVAILABLE = "The invite isn't ready yet — " + NET_NAME +
  " is still joining the town. Try again in a minute.";
export const HOME_INVITE_NOT_ADMIN = "Only an admin of this town can create invites.";
export const HOME_INVITE_NOT_IN_NETWORK = "This computer is no longer in this town, so it can't create invites.";
export const HOME_INVITE_BAD_NAME = "The name for this invite is too long or has characters that are not allowed. Use a shorter, simpler name.";
export const HOME_INVITE_UNREACHABLE = "Couldn't reach " + NET_NAME + " on this computer. Check that it is running, then try again.";
export const HOME_INVITE_FAILED_PLAIN = "Couldn't create the invite. Try again in a minute.";
export const homeInviteFailed = (message: string): string => "Couldn't create the invite: " + message.replace(/[.\s]+$/, "") + ".";
export const HOME_INVITE_STALE = "The town changed — click \"Invite a member\" again.";
export const HOME_REACH_ISSUER_ONLY = "Only this computer can accept the new member. Don't turn it off until the new member joins.";
export const HOME_REACH_ISSUER_ONLY_APP = "Only this phone can accept the new member. Keep Mesh Town connected until the new member joins.";
export const HOME_REACH_ISSUER_AND_ONE = "If possible, keep this computer on until the new member joins.";

// join-actions.ts
export const HOME_INVITE_EMPTY = "Paste the invite first.";
export const HOME_INVITE_INVALID = "This doesn't look like an invite. Copy the whole invite again and paste it here.";
export const HOME_LABEL_EMPTY = "Enter a name, for example \"family\".";
export const JOIN_STALLED = NET_NAME + " didn't respond after joining the town. Open the \"Diagnostics\" tab and look in the log for details.";
export const JOIN_STALLED_APP = NET_NAME + " didn't respond after joining the town. Try again later.";
export const JOIN_STALLED_SILENT = NET_NAME + " didn't respond after joining the town. Look in the meshtown.log file next to the settings file, or in the terminal window where you started " + NET_NAME + ".";
export const JOIN_WAITING = "Invite sent. Waiting for a town member to come online and accept this computer. This page will update.";
export const waitingStatusText = (netQuoted: string): string =>
  "Invite sent. Waiting for a member of" + netQuoted + forDevice(" to come online and accept this computer. This page will update.");
export const HOME_JOIN_ACTION = "join the town";
export const homeLabelTooLong = (max: string): string => `The name is too long. Use up to ${max} characters.`;
export const HOME_CREATE_FAILED = "Couldn't create the town — try again";
export const joinedStatusText = (netQuoted: string): string =>
  NET_NAME + " is restarting and joining the town" + netQuoted +
  ". The status will appear here in a few seconds.";

// join-progress.ts, join-wait.ts
export const SEARCH_SUB = "Waiting for the member who sent the invite (or another member listed in it) to come online. This usually takes up to a minute. Keep this page open.";
export const ENTER_SUB = NET_NAME + " is restarting and joining the town. This takes a few seconds.";
export const HOME_PROGRESS_SEARCHING = "Looking for the town…";
export const HOME_PROGRESS_ENTERING = "Joining the town…";
export const searchingMainText = (label: string): string => "Looking for the town" + label + "…";
export const enteringMainText = (label: string): string => "Joining the town" + label + "…";
export const inviteWaitingText = (netQuoted: string): string =>
  "Waiting for members of the town" + netQuoted + " to come online. As soon as one of the members from the invite is online, " + NET_NAME + " will join the town.";

// ring-text.ts
export const ringCenterMainText = (online: number, total: number): string => `${online} of ${total}`;
export const HOME_RING_ALONE = "only you";
export const HOME_RING_NO_NET = "no town";
export const HOME_RING_ONLINE = "online";
export const ringViaGroupText = (n: number): string => `Exits: ${n}`;
export const ringClientGroupText = (n: number): string => `Opening sites through you: ${n}`;
export const ringMembersOnlineText = (online: number, total: number): string => `${online} of ${total} other ${total === 1 ? "member" : "members"} online`;
export const ringViaLegendText = (label: string, relayed = false): string =>
  `Your exit: ${label}${relayed ? " — through another member" : ""}`;
// The ring tooltip lines.
export const TIP_EXIT_NONE = "Exit: not chosen";
export const TIP_EXIT_RELAYED = " (slower route)";
export const TIP_EXIT_BUSY = " (overloaded)";
export const TIP_NO_MEMBERS = "No other members yet";
export const tipExitLine = (names: string, notes: string): string => `Exit: ${names}${notes}`;
const TIP_LIST_LABEL = { client: "Uses this computer as exit", online: "Online", offline: "Offline" } as const;
export const tipListLine = (group: keyof typeof TIP_LIST_LABEL, names: string): string => `${TIP_LIST_LABEL[group]}: ${names}`;
export const HOME_RING_RELAYING = "Passing traffic for other members";

// use-join.ts
export const HOME_TITLE_CREATE = "Create a new town";
export const HOME_TITLE_JOIN = "Join with an invite";
export const HOME_BUTTON_JOIN = "Join";
