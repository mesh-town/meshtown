/* Texts of the "Connect the browser" card and of stopping the node: fixed texts.
 * The product name comes from `NET_NAME`; consumers (the card, the "Settings" section, the confirmation dialog)
 * import the constants from here. */

import { NET_NAME } from "./words.ts";

export const PAC_TITLE = "Connect the browser to " + NET_NAME;
export const PAC_INTRO = `Enter this address once in your computer's proxy settings. After that, the browser opens sites through ${NET_NAME} by itself whenever you choose an exit. No password needed.`;
export const PAC_ADDR_LABEL = "Setup address (PAC):";
export const PAC_WHY = `This is the address the browser uses to find out which sites to open through ${NET_NAME}.`;
export const PAC_COPY_FALLBACK = "Clipboard unavailable — select the address and copy it manually.";
export const PAC_NO_EXIT_NOTE = `While "Exit via…" is set to "Directly, without an exit", sites open directly. That's expected.`;

export const OS_LABEL = "Your system:";

export const WINDOWS_STEPS: string[] = [
  "Open \"Settings\" → \"Network & internet\" → \"Proxy\".",
  "Next to \"Use setup script\", click \"Set up\".",
  "Turn on \"Use setup script\", paste the address into \"Script address\" and click \"Save\".",
  "If \"Use a proxy server\" under \"Manual proxy setup\" is on (for example, from earlier " + NET_NAME + " instructions), turn it off.",
];
export const WINDOWS_SMALL: string[] = [
  "On Windows 10: \"Settings\" → \"Network & Internet\" → \"Proxy\" — turn on \"Use setup script\", paste the address into \"Script address\" and click \"Save\".",
];
export const ANDROID_INTRO = `On Android, ${NET_NAME} is an app — the phone joins the network by itself and doesn't need this computer.`;
export const ANDROID_STEPS: string[] = [
  "Open the downloaded file. If Android asks, allow installing apps from your browser.",
  "On this computer, create an invite for the phone: \"Network invite\" below → \"Invite a member\". Send it to the phone — each invite works once.",
  "In the app, tap \"Join with an invite\" and paste the invite.",
  "Choose an exit and tap \"Connect\" at the bottom of the screen.",
];
export const IOS_NO_APP = `There is no ${NET_NAME} app for iPhone and iPad. They can still open sites through ${NET_NAME} on your router or on a computer on the same Wi‑Fi.`;

export const MANUAL_TOGGLE = "Not working? Set up manually ▸";
export const MANUAL_TOGGLE_OPEN = "Not working? Set up manually ▾";
export const MANUAL_INTRO_BASE = "Some programs can't use the setup address. Enter the server and port by hand, proxy type \"SOCKS5\". First turn off the setup address if you entered it above. A program set up this way opens nothing while " + NET_NAME + " is off, whatever you chose above.";
export const MANUAL_TAIL_MAC = "First turn off \"Automatic Proxy Configuration\" if you turned it on following the steps above.";
export const MANUAL_TAIL_LINUX = "If you turned on auto-config following the steps above, first switch it to manual mode.";
export const MANUAL_TAIL_WINDOWS = "If you have already turned on proxy auto-config, turn it off first.";
export const PAC_COPY_ARIA = "Copy address of the PAC file";
export const HOST_COPY_ARIA = "Copy address of the proxy";
export const MANUAL_BROWSER_HINT = "Firefox is configured separately — choose it below. The steps are the same for Chrome, Edge and Safari.";
export const MANUAL_BROWSER_HINT_NO_SAFARI = "Firefox is configured separately — choose it below. The steps are the same for Chrome and Edge.";
export const WIZARD_AGAIN = "Open step-by-step setup";

export type StopFacts = { strict: boolean; vpn: boolean };

const STOP_BACK = " After it starts, everything comes back in about 15 seconds.";

function stopOutcome(f: StopFacts): string {
  const site = f.strict ? "don't open (local addresses do)." : "open directly, without an exit.";
  return `While ${NET_NAME} is stopped, sites in the browser ${site}${f.vpn ? " VPN turns off too: apps connect directly." : ""}`;
}

export function stoppedNote(f: StopFacts, app: boolean): string {
  const restart = app ? ` To start it again, open the ${NET_NAME} app.` : ` To start it again, use the ${NET_NAME} icon near the clock → "Start ${NET_NAME}".`;
  return stopOutcome(f) + STOP_BACK + restart;
}

export const confirmStopText = (f: StopFacts): string => `Stop ${NET_NAME}? ` + stopOutcome(f) + STOP_BACK;

export const SCOPE_QUESTION = `Where should ${NET_NAME} open sites?`;
export const SCOPE_SYSTEM = "All apps on this computer";
export const SCOPE_BROWSER = "Only in one browser";
export const FIREFOX_STEPS: string[] = [
  "In Firefox open \"Settings\" → \"General\" and scroll down to \"Network Settings\".",
  "Click \"Settings…\".",
  "Choose \"Automatic proxy configuration URL\" and paste the address into the field below it.",
  "Click \"OK\".",
];
export const BROWSER_LABEL = "Browser";
export const BROWSER_FIREFOX = "Firefox";
export const BROWSER_OTHER = "Other browser";
export const OTHER_BROWSER_NO_PROXY = "Chrome, Edge, Brave and other Chromium browsers, as well as Safari, have no proxy setting of their own — they use the system one.";
export const OTHER_BROWSER_EASIEST = "Easiest: choose";
export const OTHER_BROWSER_EXTENSION = "To keep other apps off " + NET_NAME + ", install a proxy extension in the browser (for example, FoxyProxy for Chrome and Edge), choose its PAC / \"auto-configuration URL\" mode and paste the address above.";
export const OTHER_BROWSER_SAFARI = "Safari has no proxy extensions — use the system setting.";

export const MAC_STEPS: string[] = [
  "Open \"System Settings\" → \"Network\" and choose your connection (Wi‑Fi or Ethernet).",
  "Click \"Details…\" and open \"Proxies\".",
  "If \"SOCKS proxy\" is on (for example, from earlier " + NET_NAME + " instructions), turn it off.",
  "Turn on \"Automatic Proxy Configuration\" (in some versions — \"Auto Proxy Configuration\") and paste the address into the \"URL\" field.",
  "Click \"OK\".",
];
export const MAC_SMALL: string[] = [
  "The setting applies to one connection: if you switch between Wi‑Fi and Ethernet, repeat it for the other one.",
  "On macOS 12 and earlier: \"Network\" → \"Advanced…\" → \"Proxies\".",
];

export const LINUX_STEPS: string[] = [
  "Open \"Settings\" → \"Network\" → \"Proxy\".",
  "Turn on \"Network Proxy\", choose \"Automatic\" in the \"Configuration\" list and paste the address into the \"Configuration URL\" field.",
  "Click \"Save\" in the window header. GNOME 44 has no such button — the address is applied immediately.",
];
export const LINUX_SMALL: string[] = [
  "On GNOME 43 and earlier: \"Settings\" → \"Network\" → the \"Network Proxy\" row → the gear; choose \"Automatic\" and paste the address into the \"Configuration URL\" field. There is no \"Save\" button — the address is applied immediately.",
  "On KDE: \"System Settings\" → \"Network & Connectivity\" → \"Wi‑Fi & Internet\" (in Plasma 5 — \"Network Settings\") → \"Proxy\" → \"Use proxy configuration URL\".",
];

export const MODE_QUESTION = `How should this computer use ${NET_NAME}?`;
export const MODE_PROXY = "Proxy (recommended)";
export const MODE_PROXY_NOTE = `Apps with a proxy setting (browsers and many others) go through ${NET_NAME}. You paste one address into their settings. No administrator rights; the rest of the computer works as before.`;
export const MODE_TUNNEL = "VPN";
export const MODE_TUNNEL_NOTE = `The apps you pick go through ${NET_NAME} on their own, nothing to paste. Works for any app, even without a proxy setting: games, messengers, the command line. Windows will ask for administrator rights once, when you first turn it on.`;
export const APPS_QUESTION = `Which apps go through ${NET_NAME}?`;
export const APPS_ONLY = "Only the apps I choose";
export const APPS_ALL = "All apps";
export const APPS_INPUT_LABEL = "App name or full path";
export const APPS_INPUT_PLACEHOLDER = "chatapp.exe";
export const APPS_ADD = "Add";
export const APPS_BROWSE = "Browse…";
export const APPS_REMOVE = "Remove";
export const APPS_NEED_ONE = "Add at least one app.";
export const APPS_NEED_ONE_OR_ALL = "Add an app, or choose All apps";
export const APPS_LIVE_NOTE = "Applies the next time VPN turns on";
export const APPS_SUMMARY_ALL = "All apps";
export const APPS_SUMMARY_COUNT = (n: number): string => (n === 1 ? "1 app" : `${n} apps`);
export const APPS_SUMMARY_LINK = "Change";
export const APPS_SAVE_FAILED = "Couldn't save the app list. Try again.";
export const TUNNEL_TURN_ON = "Turn on VPN";
export const TUNNEL_USE_PROXY = "Use proxy settings instead";
export const TUNNEL_TRY_AGAIN = "Try again";
export const TUNNEL_REPAIR = "Repair";
export const TUNNEL_SWITCH_LABEL = "VPN";
export const TUNNEL_SWITCH_NOTE = "Windows asks for administrator rights once, the first time. After that VPN turns on by itself, also after a restart.";
export const TUNNEL_STATE_OFF = "Off";
export const TUNNEL_PANEL_OFF = `VPN is off — nothing goes through ${NET_NAME} yet.`;
export const TUNNEL_PANEL_DONE = "VPN is on. You can close this page.";
export const TUNNEL_STOP_NOTE = `Good to know: when ${NET_NAME} stops, VPN turns off with it and apps connect directly, from your real location. VPN has no "keep closed" option yet.`;
export const TUNNEL_STATE_STARTING = "Turning on… If Windows asks, allow the change.";
export const TUNNEL_STATE_ON = `On · all apps go through ${NET_NAME}`;
export const TUNNEL_STATE_ON_CHOSEN = `On · the chosen apps go through ${NET_NAME}`;
export const TUNNEL_STATE_ON_IFACE = (iface: string, chosen = false): string => `${chosen ? TUNNEL_STATE_ON_CHOSEN : TUNNEL_STATE_ON} (${iface})`;
export const TUNNEL_STATE_ERROR = (reason: string | null): string => (reason ? `Couldn't turn on: ${reason}` : "Couldn't turn on VPN.");
export const TUNNEL_NO_RIGHTS = "Couldn't get administrator rights.";
export const TUNNEL_BANNER_REPAIR = "Network settings from a previous run were not restored.";
export const TUNNEL_ACTION_FAILED = "Couldn't change VPN. Try again.";
