// Texts of the About section.

export const ABOUT_SITE_URL = "https://mesh-town.github.io/";
export const ABOUT_VERSION_LABEL = "Version";
export const ABOUT_NO_VERSION = "—";
export const ABOUT_CHECKING = "Checking for updates…";
export const ABOUT_LATEST = "This is the latest version.";
export const ABOUT_CHECK_FAILED = "Could not check for updates.";
export const ABOUT_CHECK_AGAIN = "Check again";
export const ABOUT_UPDATE = "Update";
export const ABOUT_COMMANDS_TITLE = "Update with the tool that installed Mesh Town:";
export const ABOUT_COMMANDS: [string, string][] = [
  ["macOS Homebrew", "brew upgrade meshtown"],
  ["Debian, Ubuntu", "sudo apt update && sudo apt upgrade"],
  ["Flatpak", "flatpak update"],
  ["OpenWrt, Keenetic", "opkg update && opkg upgrade meshtown"],
  ["OpenWrt 25.12", "apk update && apk upgrade meshtown"],
];
export const ABOUT_COMMANDS_MANUAL = "Windows, macOS without Homebrew, Linux archive: download the new file with the button above and install it again.";
export const ABOUT_DEBUG_TITLE = "Debug";
export const ABOUT_SHARE_LOG = "Share log…";
export const ABOUT_DEBUG_HINT =
  "The file has the version, the state and the log of this phone. It shows network addresses, member names and the sites you opened. It hides keys, invite codes and page links. Send it only to the person who helps you.";
export const ABOUT_LOG_READERS = "Let members read this log";
export const ABOUT_LOG_READERS_HINT = "They get the log file while this device is online. It shows the sites you opened.";
export const ABOUT_LOG_READERS_TOWNS_HINT = "The file has the log of all your towns and the state of your main town.";
export const ABOUT_LOG_READERS_NOBODY = "Nobody can read the log yet. Choose a member.";
