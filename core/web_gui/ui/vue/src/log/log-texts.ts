/* Texts of the "Log" section: buttons, captions, the hint about the line ring, polling messages. */

import { NET_NAME } from "../common/words.ts";

export const LOG_STORE_MISSING = "LogSection: store not provided (STORE_KEY)";
export const LOG_NETWORK_LABEL = "Town:";
export const LOG_ALL_NETWORKS = "All towns";
export const LOG_TAG_ALL = "all";
export const LOG_SEARCH_PLACEHOLDER = "search in lines";
export const LOG_SEARCH_EMPTY = "Nothing found";
export const LOG_AUTOSCROLL = "Auto-scroll";
export const LOG_RESUME = "Resume";
export const LOG_PAUSE = "Pause";
export const LOG_DOWNLOAD = "Download the full log";
export const LOG_REPORT_DOWNLOAD = "Download support report";
export const LOG_REPORT_HINT = "The file has the version, the state and the log. It shows the network addresses of this computer, member names and site names. It hides keys, invite codes and page links. Send it only to the person who helps you.";
export const LOG_WINDOW_LABEL = NET_NAME + " log";
export const LOG_LOADING = "Loading log…";
export const LOG_GAP_TEXT = "⋯ lines skipped here: " + NET_NAME + " erased them before the page could read them ⋯";
export const LOG_RING_HINT_TAIL = " lines of the log, in memory. When " + NET_NAME + " restarts, these lines are lost. To keep the log, click \"" + LOG_DOWNLOAD + "\".";
export const LOG_RING_HINT_HEAD = NET_NAME + " keeps only the last ";
export const LOG_POLL_FAILED_PREFIX = "Couldn't update the log: ";
export const LOG_POLL_FAILED_RETRY = "Couldn't update the log — try again";
