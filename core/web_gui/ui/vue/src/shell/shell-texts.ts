// Shell texts: tabs and section titles, connection strips, tab captions.

import { NET_NAME } from "../common/words.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";

export const SHELL_NO_STORE = "AppShell: store not provided (STORE_KEY)";

export const SHELL_TAB_HOME = "Home";
export const SHELL_TAB_PEERS = "Towns";
export const SHELL_TAB_APPS = "Apps";
export const SHELL_TAB_DOMAINS = "Sites";
export const SHELL_TAB_MORE = "More";
export const SHELL_TAB_NETWORK = "Diagnostics";
export const SHELL_TAB_SETTINGS = "Settings";
export const SHELL_TAB_ABOUT = "About";

export const SHELL_RESTARTED = NET_NAME + " is responding again";
export const SHELL_BAD_ORIGIN = "You opened this page from the wrong address. Open it from the " + NET_NAME + " icon near the clock.";
export const SHELL_BAD_ORIGIN_APP = "You opened this page from the wrong address. Open it from the " + NET_NAME + " app.";
export const SHELL_BAD_PEER = "This device can't open the " + NET_NAME + " page now. Open the page on the computer that runs " + NET_NAME + ".";
export const shellBadOriginText = (body?: { error?: string } | null): string => {
  if (body?.error === "bad_peer") return SHELL_BAD_PEER;
  return inAppPage() ? SHELL_BAD_ORIGIN_APP : SHELL_BAD_ORIGIN;
};
export const SHELL_STOPPED = NET_NAME + " is stopped. To start it, click the " + NET_NAME + " icon near the clock and choose \"Start " + NET_NAME + "\". You don't need to reload the page.";
export const SHELL_STOPPED_APP = NET_NAME + " is stopped. To start it, open the " + NET_NAME + " app. You don't need to reload the page.";
export const SHELL_CHANGED = "Settings were changed in another browser tab or by " + NET_NAME + " itself";

export const SHELL_RELOAD = "Reload";
export const SHELL_TOKEN_URL_PLACEHOLDER = "page link";
export const SHELL_TOKEN_URL_APPLY = "Open";
export const SHELL_TAB_UNSAVED = "You have unsaved changes";

// The node identity strip: the Rust test `identity_texts_match_page` reads these phrases verbatim.
export const IDENTITY_DECLINED_NOTE = NET_NAME + " runs without a settings file. It doesn't keep changes after a restart.";
export const IDENTITY_PROBLEM_NOTE = NET_NAME + " can't read its settings file";
export const IDENTITY_PRESERVED_NOTE = NET_NAME + " couldn't update the settings file. It did not change the file, so nothing is lost. Don't delete this file: it may contain access to your town. ";
export const restartConsequenceText = (who: string): string => "If " + NET_NAME + " restarts now, members will see " + who + " as a new member.";
export const IDENTITY_DETAILS_LABEL = "Show details";
