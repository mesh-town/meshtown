/* Texts of the Home cards (`.vue` templates): browser connection, exit choice, invite, joining a network,
 * computer name, the ports question, the "Three steps" setup, the status panel. */

import { forDevice } from "../common/device.ts";
import { NET_NAME } from "../common/words.ts";
import { inAppPage } from "./browser/browser-setup.ts";

// HomeSection
export const HOME_LOADING = "Loading…";

// BrowserCard
export const HOME_COPY_ADDR = "Copy address";
export const HOME_COPY_PORT = "Copy port";
export const HOME_COPY_SHORT = "Copy";
export const HOME_COPIED = "Copied";
export const HOME_LAN_LEAD_SINGLE = "For other devices on the local network: address";
export const HOME_LAN_LEAD_HOME = "For a phone and TV on the home network: address";
export const HOME_LAN_LEAD_MULTI = "For other devices:";
export const HOME_LAN_TYPE = ", proxy type HTTP or SOCKS5";
export const HOME_PROXY_OFF = "The browser proxy is off — turn it on in";
export const HOME_PROXY_OFF_LINK = "\"Settings\"";
export const HOME_OS_GROUP_LABEL = "Your system";
export const HOME_BROWSER_GROUP_LABEL = "Your browser";

// ExitCard
export const HOME_EXIT_TITLE = "Choose an exit";
export const HOME_EXIT_EXPLAIN = "An exit is a member whose internet you use to open sites: sites see their IP address, not yours.";
export const HOME_EXIT_DIRECT = "Directly, without an exit";
export const HOME_EXIT_SEARCHING = "Looking for other members… Members appear in the list when "+NET_NAME+" finds them.";
export const HOME_EXIT_NONE = "No other member offers their connection as an exit yet, so sites open directly.";
export const HOME_EXIT_LIST_HINT_STRICT = "Sites open through the member you choose. If that member goes offline, sites don't open.";
export const HOME_EXIT_LIST_HINT = "Sites open through the member you choose. If that member goes offline, sites open directly.";
export const HOME_EXIT_LIST_CHANGE = "Change this in Settings";
export const HOME_FIND_LEAD = "Not sure which member to use? Check a site. " + NET_NAME + " adds it to your Sites list, and other members get the result:";
/** In the phone app there is no Sites tab, so the label does not name it. */
export const HOME_FIND_LEAD_APP = "Not sure which member to use? Check a site:";
export const homeFindLead = (): string => (inAppPage() ? HOME_FIND_LEAD_APP : HOME_FIND_LEAD);
export const HOME_FIND_PLACEHOLDER = "for example, example.com";
export const HOME_FIND_ARIA = "Site to check";
export const HOME_FIND_BTN = "Check";
export const HOME_FIND_NO_NET = "Join a town to check sites through other members.";
export const findCheckingText = (domain: string): string => "Checking " + domain + " with other members…";
export const findEmptyText = (domain: string): string => domain + " doesn't open through any other member.";
export const findOkText = (domain: string): string => domain + " opens through:";

// InviteCard
export const HOME_INVITE_TITLE = "Invite to this town";
export const HOME_INVITE_BTN = "Invite a member";
export const HOME_INVITE_HINT = "After you create the invite, a window shows how to send it. The invite works once and is valid for 24 hours. Send it to one person in a private message.";
export const HOME_INVITE_FOR_LABEL = "Name for this invite (only admins see it)";
export const HOME_INVITE_FOR_EXAMPLE = "Example: Anna, laptop";
export const HOME_INVITE_VALUE_ARIA = "Invite to send";

// JoinCard
export const HOME_JOIN_FIELD_LABEL = "Invite you received";
export const HOME_JOIN_PLACEHOLDER = "Paste the invite here";
export const HOME_JOIN_ERROR_ARIA = "Invite error";
export const HOME_JOIN_KEY_HINT = (net: string): string => `This is a town key, not an invite. Joining with it replaces "${net}"` + forDevice(" on this computer.");
export const HOME_JOIN_PASTE_HINT = "Paste the entire invite. If a word has a typo, " + NET_NAME + " will highlight it.";
export const HOME_ASK_ADMIN_HINT = (net: string): string => `Ask an admin of "${net}" for a new invite and paste it here.`;
export const HOME_JOIN_BUSY = "Joining…";
export const HOME_CREATE_TOGGLE = "No invite? Create a new town";
export const HOME_CREATE_LABEL = "Town name (members will see it in the invite)";
export const HOME_CREATE_PLACEHOLDER = "for example, family";
export const HOME_CREATE_ERROR_ARIA = "Town name error";
export const HOME_CREATE_BUSY = "Creating…";
export const HOME_CREATE_BTN = "Create town";

// NodeNameField
export const HOME_NAME_LABEL = "This computer's name";
export const HOME_NAME_LABEL_PHONE = "This phone's name";
export const HOME_NAME_PLACEHOLDER = "for example, Home laptop";
export const HOME_NAME_HINT = "Other members see this name. Leave the field empty to get a random name.";

// SetupWizard
export const HOME_WIZARD_NOT_JOINED = "You haven't joined a town yet";
export const HOME_WIZARD_INVITE_HINT = "If you have an invite, join that town. If you have no invite, create your own town. Then invite people you trust.";
export const HOME_WIZARD_TOWN_EXPLAIN = "A town is a private group of computers. Only its members can reach each other.";
export const HOME_WIZARD_JOIN_BTN = "Join with an invite";
export const HOME_WIZARD_CREATE_BTN = "Create a new town";
export const HOME_WIZARD_TITLE = "Set up " + NET_NAME;
export const HOME_WIZARD_JOINED = "✓ You joined the town";
export const HOME_WIZARD_RESTART = "Restart " + NET_NAME + ". Then open this page again.";
export const HOME_WIZARD_JOINED_NOT_RUNNING = "The town is saved, but " + NET_NAME + " isn't running yet";
export const HOME_WIZARD_STEP_EXIT = "Choose an exit";
export const HOME_WIZARD_DONE = "Done";
export const HOME_WIZARD_STEP_CONNECT = "Tap Connect at the bottom of the screen";
export const HOME_WIZARD_STEP_CONNECT_TV = "Press Connect on the left panel";
export const HOME_WIZARD_MORE = "More options";
export const HOME_WIZARD_STRICT_Q = "When " + NET_NAME + " is stopped";
export const HOME_WIZARD_STRICT_LEAD = "While " + NET_NAME + " runs, sites see your exit's location. Choose what the browser does when it can't reach " + NET_NAME + " or your exit. This happens, for example, when you quit " + NET_NAME + " or the exit goes offline.";
export const HOME_WIZARD_STRICT_OFF = "Open sites directly";
export const HOME_WIZARD_STRICT_OFF_HINT = "Sites keep working, but they see where you really are.";
export const HOME_WIZARD_STRICT_ON = "Never open sites directly";
export const HOME_WIZARD_STRICT_VPN_OFF = "Let apps connect directly";
export const HOME_WIZARD_STRICT_VPN_ON = "Keep apps offline";
export const HOME_WIZARD_STRICT_ON_HINT = "Sites don't open until " + NET_NAME + " and your exit are back. Choose this if a bank or another service locks your account when you sign in from another country.";
export const HOME_PHONE_TITLE = "This phone";
export const HOME_NAME_SAVE = "Save";

// BrowserCard
export const HOME_CARD_TITLE_VPN = "How this computer uses " + NET_NAME;

// StatePanel
export const HOME_PANEL_ARIA = "How sites open right now";
export const HOME_PANEL_PICK_OTHER = "Choose another exit";
export const HOME_PANEL_DIRECT = "Stop using an exit";

// ThisComputerCard
export const HOME_COMPUTER_TITLE = "This computer";
export const HOME_COMPUTER_CHANGE = "Change";
export const homeComputerAppLine = (net: string, name: string): string => `This phone's name in "${net}": ${name}.`;
export const homeComputerAllow = (net: string): string => forDevice(`Let members of "${net}" open sites through this computer`);

// The same question under the virtual network answer: what the chosen apps do while the node is stopped.
export const HOME_WIZARD_STRICT_VPN_LEAD = "Choose what the apps do while " + NET_NAME + " is stopped.";
export const HOME_WIZARD_STRICT_VPN_ON_CHOSEN = "While " + NET_NAME + " is stopped, the chosen apps can't go online. Local addresses still work.";
export const HOME_WIZARD_STRICT_VPN_ON_ALL = "While " + NET_NAME + " is stopped, no app but " + NET_NAME + " can go online. Local addresses still work.";
export const HOME_WIZARD_STRICT_VPN_OFF_CHOSEN = "While " + NET_NAME + " is stopped, the chosen apps connect directly, from your real location.";
export const HOME_WIZARD_STRICT_VPN_OFF_ALL = "While " + NET_NAME + " is stopped, apps connect directly, from your real location.";
export const HOME_WIZARD_STRICT_VPN_LATER = "The change takes effect the next time the virtual network turns on.";

// The state panel when the virtual network is wanted but not running.
export const HOME_PANEL_JOIN = "Join a town";
export const HOME_PANEL_VPN_ON = "Turn on the virtual network";
export const HOME_PANEL_VPN_RETRY = "Try again";
export const HOME_PANEL_VPN_CANCEL = "Cancel";
export const HOME_VPN_REFUSED_SUB = "You did not allow administrator rights. The virtual network stays off.";
export const HOME_VPN_OFF_MAIN_PROXY = `The virtual network is off — only apps with the proxy in their settings go through ${NET_NAME}`;
export const HOME_VPN_OFF_MAIN = "The virtual network is off — apps connect directly";
export const HOME_VPN_OFF_SUB = (exit: string): string => `Turn it on to send apps through ${exit}.`;
export const HOME_VPN_OFF_SUB_NO_EXIT = "Turn it on. Then choose an exit below.";
export const HOME_VPN_STARTING = "Turning on the virtual network…";
export const HOME_VPN_FAILED = "Couldn't turn on the virtual network";

// SharedPortsCard
export const HOME_PORTS_TITLE = "Shared ports";
export const HOME_PORTS_OPEN = "Open Shared ports";
export const HOME_PORTS_EMPTY = "Nobody has shared a port yet. To open a program of this computer to members, click Share port.";
const portsCount = (n: number): string => (n === 1 ? "1 port" : `${n} ports`);
export const homePortsLine = (shared: number, mine: number): string => `${portsCount(shared)} shared with you · ${portsCount(mine)} you share`;
