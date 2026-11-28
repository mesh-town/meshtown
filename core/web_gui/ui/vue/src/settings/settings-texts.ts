/* Texts of the "Settings" section: the page, the save bar, field captions, notes and action messages. */

import { NET_NAME } from "../common/words.ts";
import { forDevice } from "../common/device.ts";
import { stoppedNote } from "../common/pac-texts.ts";
import type { StopFacts } from "../common/pac-texts.ts";
import { inAppPage } from "../home/browser-setup.ts";

// --- Page ---
export const SETTINGS_STORE_MISSING = "STORE_KEY not provided";
export const SETTINGS_RESTART_NOTE = "Fields marked \"after restart\" take effect when " + NET_NAME + " restarts. After you save your changes, a \"Restart Mesh Town\" button appears at the bottom.";
export const SETTINGS_LOADING = "Loading settings…";
export const SETTINGS_CONFLICT_TITLE = "The settings changed while you were editing";
export const SETTINGS_CONFLICT_HINT = "They were changed in another browser tab or by Mesh Town itself. Choose which changes to keep.";
export const SETTINGS_CONFLICT_RELOAD = "Reload (your changes will be lost)";
export const SETTINGS_CONFLICT_OVERWRITE = "Save my changes over them";
export const SETTINGS_FILE_LABEL = "Settings file";
export const SETTINGS_BROKEN_TITLE = "The settings file can't be read";
export const SETTINGS_BROKEN_HINT = "If you save the settings here, " + NET_NAME + " writes a new file. The old file stays in the same folder under the name";
export const SETTINGS_BAD_FILE_NAME = "config.json.bad-<date>";
export const SETTINGS_FIELD_ERRORS_HINT = NET_NAME + " couldn't read some settings in the file. It uses default values for them:";
export const SETTINGS_MAIN_TITLE = "General";
export const SETTINGS_NET_TITLE = "Network";
export const SETTINGS_LEAVE_TITLE = "Leave network";
export const SETTINGS_LEAVE_BTN = "Leave network…";
export const leaveHint = (net?: string | null): string =>
  forDevice("This computer leaves " + (net ? "\"" + net + "\"" : "the network") + " permanently. To join again, you need a new invite.");
export const SETTINGS_STOP_PREFIX = "Stop ";
export const SETTINGS_EXPERT_TITLE = "Advanced";
export const SETTINGS_PAGE_TITLE = "Page";
export const SETTINGS_SAME_NETS_LINK = "change";

// --- Field row, token ---
export const SETTINGS_RESTART_BADGE = "after restart";
export const SETTINGS_TOKEN_TITLE = "Persistent " + NET_NAME + " token";
export const stoppedNoteText = (f: StopFacts): string => stoppedNote(f, inAppPage());
export const SETTINGS_TOKEN_DESC_APP = "Used by scripts. You don't need it to sign in: use your password.";
export const settingsTokenDescText = (): string => (inAppPage() ? SETTINGS_TOKEN_DESC_APP : SETTINGS_TOKEN_DESC);
export const SETTINGS_TOKEN_DESC = "The tray icon and scripts use it. You don't need it to sign in. Sign in with your password or with the link that Mesh Town prints at startup. This link has a temporary token.";
export const SETTINGS_TOKEN_HIDE = "Hide";
export const SETTINGS_TOKEN_SHOW = "Show";
export const SETTINGS_TOKEN_REVOKE = "Replace";

// --- Save bar ---
export const SETTINGS_DIRTY_HINT = "You have unsaved changes";
export const SETTINGS_SAVE = "Save";
export const SETTINGS_RESET = "Discard changes";
export const SETTINGS_RESTART_NODE = "Restart " + NET_NAME;

// --- Choice options ---
export const SETTINGS_EVERY_5_MIN = "every 5 minutes";
export const SETTINGS_EVERY_15_MIN = "every 15 minutes";
export const SETTINGS_EVERY_30_MIN = "every 30 minutes";
export const SETTINGS_EVERY_HOUR = "every hour";
export const SETTINGS_EVERY_6_HOURS = "every 6 hours";
export const SETTINGS_EVERY_MINUTE = "every minute";
export const SETTINGS_EVERY_10_MIN = "every 10 minutes";
export const SETTINGS_SOCKS_LOCALHOST = "This computer only";
export const SETTINGS_SOCKS_LOCALNET = "Local network devices (TV, phone)";
export const SETTINGS_WEB_LOCALHOST = "From this computer only";
export const SETTINGS_WEB_LOCALNET = "From this computer and the local network";

// --- Field captions ---
export const SETTINGS_DESC_SOCKS_ACCESS =
  "In local network mode the proxy has no password. Any device on your local network can use it. A device on guest Wi-Fi can use it too, if guest Wi-Fi is not separate from your network. This change takes effect after " + NET_NAME + " restarts.";
export const SETTINGS_TITLE_AUTOSTART = "Start at login";
export const SETTINGS_TITLE_TUNNEL = "Virtual network";
export const SETTINGS_DESC_TUNNEL = "Apps from the Apps tab send their traffic through " + NET_NAME + ". With the \"All apps\" option, all traffic goes through " + NET_NAME + ".";
export const SETTINGS_TITLE_SOCKS_ENABLED = "Browser proxy";
export const SETTINGS_DESC_SOCKS_ENABLED = "Lets the browser and apps with a proxy setting open sites through " + NET_NAME + ".";
export const SETTINGS_TITLE_SOCKS_PORT = "Proxy port (SOCKS5 and HTTP)";
export const SETTINGS_TITLE_SOCKS_STRICT = "Never open sites directly";
export const SETTINGS_DESC_SOCKS_STRICT = "A browser that uses the setup address opens no sites while " + NET_NAME + " or your exit is unavailable. Without this setting, it opens sites directly. Use this for services that refuse sign-ins from another country. When the virtual network is on, the chosen apps also can't connect while " + NET_NAME + " is stopped. This does not apply to a proxy you enter by hand.";
export const SETTINGS_TITLE_SOCKS_ACCESS = "Who can use the proxy";
export const SETTINGS_TITLE_CHECKS_ENABLED = "Check sites from the list";
export const SETTINGS_TITLE_CHECKS_INTERVAL = "How often to check sites";
export const SETTINGS_TITLE_DOH_SERVER = "Server for checking site addresses";
export const SETTINGS_DESC_HOST_PORT = "An address like host:port.";
export const SETTINGS_TITLE_PROVIDER_DNS = "DNS server of your internet provider (for comparison)";
export const SETTINGS_PLACEHOLDER_NOT_SET = "not set";
export const SETTINGS_DESC_PROVIDER_DNS = "Format: host:port. Leave empty to skip the comparison.";
export const SETTINGS_TITLE_PROBE_INTERVAL = "How often to check connection speed";
export const SETTINGS_DESC_PROBE_INTERVAL = "Sends test data through " + NET_NAME + " and checks that it arrives. Test sizes: 16 KiB, 256 KiB and 1 MiB.";
export const SETTINGS_TITLE_LOG_RING = "Log size";
export const SETTINGS_DESC_LOG_RING = "How many lines " + NET_NAME + " keeps in memory (from 200 to 20,000).";
export const SETTINGS_TITLE_WEB_ENABLED = NET_NAME + " web page";
export const SETTINGS_TITLE_WEB_PORT = "Web page port";
export const SETTINGS_TITLE_WEB_ACCESS = "Who can access the settings page";
export const SETTINGS_DESC_WEB_ACCESS = "This controls access to the " + NET_NAME + " settings only, not to the network or traffic. A change takes effect immediately. One exception: if the page address is 127.0.0.1 and you allow the local network, the change takes effect after " + NET_NAME + " restarts.";

export function settingsFileValueText(value: string | number): string {
  return String(value) + " — set in the file";
}

// --- Notes on fields and the bar (settings-view) ---
export const SETTINGS_RESTART_STARTED = NET_NAME + " is restarting. The settings will take effect in a few seconds.";
export const SETTINGS_WRITABLE_REASON = "Can't save: the folder with the settings file is read-only";
export const SETTINGS_BROKEN_FILE = "The settings file is damaged";
export const SETTINGS_VALUE_ON = "on";
export const SETTINGS_VALUE_OFF = "off";
export const SETTINGS_CLI_NOTE_EDITABLE = "set at startup — your edit will be saved to the file and take effect when you start " + NET_NAME + " without this command-line option";
export const SETTINGS_READONLY_WEB_ENABLED = "You can turn this off only in the settings file. When it is off, this page does not open.";
export const SETTINGS_READONLY_DEFAULT = "Can only be changed in the settings file";
export const SETTINGS_SAVED_LATE = "Saved. The change takes effect after " + NET_NAME + " restarts.";
export const SETTINGS_SAVED = "Saved";

export function settingsCliHeadText(inFile: string, effective: string): string {
  return "in file: " + inFile + " · currently in effect: " + effective + " — set at startup";
}

export const SETTINGS_CLI_TAIL = ", your edit will be saved to the file and take effect when you start " + NET_NAME + " without this command-line option";

// --- Action messages (settings-actions) ---
export const SETTINGS_CONFIRM_ROTATE = "Old links to this page will stop working immediately; this browser tab will get the new token automatically. Continue?";
export const SETTINGS_FIELD_ERRORS_MESSAGE = "There are errors in the fields — see the notes below.";
export const SETTINGS_WRITE_FAILED = "Couldn't write the settings file";
export const SETTINGS_SAVING = "Saving…";
export const SETTINGS_FAIL_SAVE = "save";
export const SETTINGS_FAIL_RESTART = "restart " + NET_NAME;
export const SETTINGS_FAIL_STOP = "stop " + NET_NAME;
export const SETTINGS_FAIL_ROTATE = "replace the token";
export const SETTINGS_TOKEN_ROTATED = NET_NAME + " made a new token and now uses it";

// --- Several networks ---
export const SETTINGS_PARTIAL = "Saved, but some networks did not accept it:";
export const SETTINGS_NAME_PER_NET = "Your name is set for each network: Networks \u2192 the network's tab \u2192 Device settings.";
export const SETTINGS_ALL_NETS = "Applies to all your networks.";
export const SETTINGS_STOP_ALL = "Stops all your networks. ";
export const SETTINGS_LEAVE_DELETE_MULTI = "To leave or delete a network, open Networks \u2192 its tab \u2192 Device settings.";
export const SETTINGS_WEB_ACCESS_MULTI = "Which connections of this computer can open this page (Wi-Fi, cable)";
