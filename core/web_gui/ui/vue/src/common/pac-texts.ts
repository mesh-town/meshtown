/* Texts of the "Connect the browser" card and of stopping the node: fixed texts.
 * The product name comes from `NET_NAME`; consumers (the card, the "Settings" section, the confirmation dialog)
 * import the constants from here. */

import { NET_NAME, SETTINGS_TITLE_SOCKS_STRICT } from "./words.ts";

export const PAC_TITLE = "Connect the browser to " + NET_NAME;
export const PAC_INTRO = `Enter this address once in your computer's proxy settings. After that, the browser opens sites through ${NET_NAME} automatically whenever you choose an exit. You don't need a password.`;
export const PAC_ADDR_LABEL = "Setup address (PAC):";
export const PAC_WHY = `The browser uses this address to learn which sites to open through ${NET_NAME}.`;
export const PAC_COPY_FALLBACK = "Couldn't copy. Select the address, then copy it by hand.";
export const PAC_NO_EXIT_NOTE = `While "Choose an exit" is set to "Directly, without an exit", sites open directly. That's expected.`;

export const OS_LABEL = "Your system:";

export const WINDOWS_STEPS: string[] = [
  "Open \"Settings\" → \"Network & internet\" → \"Proxy\".",
  "Next to \"Use setup script\", click \"Set up\".",
  "Turn on \"Use setup script\". Paste the address into \"Script address\". Click \"Save\".",
  "If \"Use a proxy server\" under \"Manual proxy setup\" is on (for example, from earlier " + NET_NAME + " instructions), turn it off.",
];
export const WINDOWS_SMALL: string[] = [
  "On Windows 10: open \"Settings\" → \"Network & Internet\" → \"Proxy\". Turn on \"Use setup script\". Paste the address into \"Script address\". Click \"Save\".",
];
export const ANDROID_INTRO = `On Android, ${NET_NAME} is an app. The phone joins the town without this computer.`;
export const ANDROID_STEPS: string[] = [
  "Open the downloaded file. If Android asks, allow your browser to install apps.",
  "On this computer, create an invite for the phone: \"Invite to this town\" below → \"Invite a member\". Send the invite to the phone. Each invite works once.",
  "In the app, tap \"Join with an invite\" and paste the invite.",
  "Choose an exit. Tap \"Connect\" at the bottom of the screen.",
];
const CONNECT_STEP_PHONE = "Choose an exit. Tap \"Connect\" at the bottom of the screen.";
const CONNECT_STEP_TV = "Choose an exit. Press \"Connect\" on the left panel.";
/** The steps for the Android app; the last one names the place of the Connect button (phone or TV). */
export const androidSteps = (tv: boolean): string[] => [...ANDROID_STEPS.slice(0, -1), tv ? CONNECT_STEP_TV : CONNECT_STEP_PHONE];
export const IOS_NO_APP = `There is no ${NET_NAME} app for iPhone and iPad. They can still open sites through ${NET_NAME} if it runs on your router or on a computer on the same Wi‑Fi.`;

export const MANUAL_TOGGLE = "Not working? Set up by hand ▸";
export const MANUAL_TOGGLE_OPEN = "Not working? Set up by hand ▾";
export const MANUAL_INTRO_LEAD = "Some apps can't use the setup address.";
export const MANUAL_INTRO_REST = "Enter the server and port. Set the proxy type to \"SOCKS5\". An app set up this way can't connect while " + NET_NAME + " is stopped. If your exit is offline, the \"" + SETTINGS_TITLE_SOCKS_STRICT + "\" setting applies to this app too.";
export const MANUAL_INTRO_BASE = MANUAL_INTRO_LEAD + " " + MANUAL_INTRO_REST;
export const MANUAL_TAIL_MAC = "If you turned on \"Automatic Proxy Configuration\" in the steps above, turn it off first.";
export const MANUAL_TAIL_LINUX = "If you chose \"Automatic\" in the steps above, change it to \"Manual\" first.";
export const MANUAL_TAIL_WINDOWS = "If you turned on \"Use setup script\" in the steps above, turn it off first.";
export const PAC_COPY_ARIA = "Copy the setup address (PAC)";
export const HOST_COPY_ARIA = "Copy the proxy address";
export const MANUAL_BROWSER_HINT = "Firefox uses its own settings. Choose it below. The steps are the same for Chrome, Edge and Safari.";
export const MANUAL_BROWSER_HINT_NO_SAFARI = "Firefox uses its own settings. Choose it below. The steps are the same for Chrome and Edge.";
export const WIZARD_AGAIN = "Open step-by-step setup";

export type StopFacts = { strict: boolean; vpn: boolean };

const STOP_BACK = ` After ${NET_NAME} starts, everything works again in about 15 seconds.`;

function stopOutcome(f: StopFacts): string {
  const site = f.strict ? "don't open. Local addresses still open." : "open directly, without an exit.";
  const vpn = f.strict ? ` Apps in the virtual network stay offline until ${NET_NAME} starts again.` : " The virtual network turns off too: apps connect directly.";
  return `While ${NET_NAME} is stopped, sites in the browser ${site}${f.vpn ? vpn : ""}`;
}

export function stoppedNote(f: StopFacts, app: boolean): string {
  const restart = app ? ` To start it again, open the ${NET_NAME} app.` : ` To start it again, click the ${NET_NAME} icon near the clock and choose "Start ${NET_NAME}".`;
  return stopOutcome(f) + STOP_BACK + restart;
}

export const confirmStopText = (f: StopFacts): string => `Stop ${NET_NAME}? ` + stopOutcome(f) + STOP_BACK;

export const FIREFOX_STEPS: string[] = [
  "In Firefox, open \"Settings\" and type proxy in the search box.",
  "Click \"Advanced settings\". Scroll to \"Proxy settings\" and click \"Configure proxy\". In older versions, click \"Settings…\".",
  "Choose \"Automatic proxy configuration URL\". Paste the address into the field below it.",
  "Click \"OK\".",
];
export const BROWSER_LABEL = "Browser";
export const BROWSER_FIREFOX = "Firefox";
export const BROWSER_OTHER = "Other browser";
export const OTHER_BROWSER_NO_PROXY = "Safari and Chromium browsers (Chrome, Edge, Brave and others) have no proxy setting of their own. They use the system proxy setting.";
export const OTHER_BROWSER_EASIEST = "Easiest: choose";
export const OTHER_BROWSER_EXTENSION = "To stop other apps from using " + NET_NAME + ", install a proxy extension in the browser (for example, FoxyProxy for Chrome and Edge). In the extension, choose the PAC mode (\"auto-configuration URL\"). Paste the address above.";
export const OTHER_BROWSER_SAFARI = "Safari has no proxy extensions — use the system setting.";

export const MAC_STEPS: string[] = [
  "Open \"System Settings\" → \"Network\". Choose your connection (Wi‑Fi or Ethernet).",
  "Click \"Details…\". Open \"Proxies\".",
  "If \"SOCKS proxy\" is on (for example, from earlier " + NET_NAME + " instructions), turn it off.",
  "Turn on \"Automatic Proxy Configuration\" (in some versions, \"Auto Proxy Configuration\"). Paste the address into the \"URL\" field.",
  "Click \"OK\".",
];
export const MAC_SMALL: string[] = [
  "The setting applies to one connection: if you switch between Wi‑Fi and Ethernet, repeat it for the other one.",
  "On macOS 12 and earlier: \"Network\" → \"Advanced…\" → \"Proxies\".",
];

export const LINUX_STEPS: string[] = [
  "Open \"Settings\" → \"Network\" → \"Proxy\".",
  "Turn on \"Network Proxy\". In the \"Configuration\" list, choose \"Automatic\". Paste the address into the \"Configuration URL\" field.",
  "Click \"Save\" in the window header. GNOME 44 has no \"Save\" button: the address takes effect immediately.",
];
export const LINUX_SMALL: string[] = [
  "On GNOME 43 and earlier: open \"Settings\" → \"Network\". In the \"Network Proxy\" row, click the gear. Choose \"Automatic\". Paste the address into the \"Configuration URL\" field. There is no \"Save\" button: the address takes effect immediately.",
  "On KDE: \"System Settings\" → \"Network & Connectivity\" → \"Wi‑Fi & Internet\" (in Plasma 5 — \"Network Settings\") → \"Proxy\" → \"Use proxy configuration URL\".",
];

export const APPS_QUESTION = `Which apps go through ${NET_NAME}?`;
export const APPS_ONLY = "Only the apps I choose";
export const APPS_ALL = "All apps";
export const APPS_INPUT_LABEL = "App name or full path";
export const APPS_INPUT_PLACEHOLDER = "chatapp.exe";
export const APPS_INPUT_PLACEHOLDER_MAC = "Chat App.app";
export const APPS_INPUT_PLACEHOLDER_LINUX = "firefox";
export const APPS_ADD = "Add";
export const APPS_FIND_LABEL = "Find an app";
export const APPS_FIND_NONE = "No installed app matches your search.";
export const APPS_ADD_BY_NAME = "Not in the list? Add an app by name or path";
export const APPS_BROWSE = "Browse…";
export const APPS_REMOVE = "Remove";
export const APPS_NEED_ONE = "Add at least one app.";
export const APPS_NEED_ONE_OR_ALL = "Add an app, or choose All apps";
export const APPS_LIVE_NOTE = "The change applies at once to new connections.";
export const APPS_SUMMARY_ALL = "All apps";
export const APPS_SUMMARY_NONE = "No apps chosen — the virtual network stays off";
export const APPS_SUMMARY_COUNT = (n: number): string => (n === 1 ? "1 app" : `${n} apps`);
export const APPS_SUMMARY_LINK = "Change";
export const APPS_SAVE_FAILED = "Couldn't save the app list. Try again.";
export const TUNNEL_TURN_ON = "Turn on the virtual network";
export const TUNNEL_USE_PROXY = "Use proxy settings instead";
export const TUNNEL_TRY_AGAIN = "Try again";
export const TUNNEL_REPAIR = "Repair";
export const TUNNEL_SWITCH_LABEL = "Virtual network";
export const TUNNEL_STATE_OFF = "Off";
export const VPN_POWER_OFF_TITLE = "The virtual network is off";
export const VPN_POWER_OFF_NOTE_PROXY = `Only apps with the ${NET_NAME} proxy in their settings go through ${NET_NAME}. Other apps connect directly. The virtual network can also carry apps that have no proxy setting. The system asks for administrator rights once.`;
export const VPN_POWER_OFF_NOTE = `Apps connect directly. Nothing goes through ${NET_NAME} yet. The system asks for administrator rights once.`;
export const VPN_POWER_STARTING_TITLE = "Turning on…";
export const VPN_POWER_STARTING_NOTE = "If the system asks for administrator rights, allow it.";
export const VPN_POWER_ON_TITLE = "The virtual network is on";
export const VPN_POWER_ON_ALL = (exit: string): string => `All apps go through ${exit}.`;
export const VPN_POWER_ON_CHOSEN = (exit: string): string => `The apps you chose go through ${exit}.`;
export const VPN_POWER_NO_EXIT_TITLE = "The virtual network is on — apps connect directly";
export const VPN_POWER_NO_EXIT_NOTE = "To send them through another member, choose an exit.";
export const VPN_POWER_NO_EXIT_TITLE_DOWN = "The virtual network is on — apps connect directly";
export const VPN_POWER_NO_EXIT_TITLE_DOWN_STRICT = "The virtual network is on — apps can't connect";
export const VPN_POWER_NO_EXIT_NOTE_DOWN = "Your exit is offline. Choose another exit.";
export const VPN_POWER_REPAIR_TITLE = "The virtual network needs repair";
export const VPN_POWER_NO_TOWN = "Join a town first. The virtual network sends apps through the members of your town.";
export const VPN_POWER_CHOOSE_EXIT = "Choose an exit";
export const VPN_POWER_TURN_OFF = "Turn off";
export const VPN_POWER_CANCEL = "Cancel";
export const VPN_POWER_ERROR_TITLE = "Couldn't turn on the virtual network";
export const VPN_POWER_ERROR_FALLBACK = "The system did not give permission, or the system service did not start. Click \"Try again\".";
export const TUNNEL_STATE_STARTING = "Turning on… If the system asks, allow it.";
export const TUNNEL_STATE_ON = `On · all apps go through ${NET_NAME}`;
export const TUNNEL_STATE_ON_CHOSEN = `On · the chosen apps go through ${NET_NAME}`;
export const TUNNEL_STATE_ON_IFACE = (iface: string, chosen = false): string => `${chosen ? TUNNEL_STATE_ON_CHOSEN : TUNNEL_STATE_ON} (${iface})`;
export const TUNNEL_STATE_ERROR = (reason: string | null): string => (reason ? `Couldn't turn on: ${reason}` : "Couldn't turn on the virtual network.");
export const TUNNEL_NO_RIGHTS = "Couldn't get administrator rights.";
export const TUNNEL_BANNER_REPAIR = NET_NAME + " did not restore your network settings after its previous run.";
export const VPN_POWER_REPAIR_NOTE = TUNNEL_BANNER_REPAIR + " Click \"Repair\" to restore them.";
export const TUNNEL_ACTION_FAILED = "Couldn't repair the network settings. Try again.";
