/* Texts of the "share the invite" window that opens after "Create invite". */

import { HOME_JOIN_FIELD_LABEL } from "../home-card-texts.ts";
import { inAppPage } from "../browser/browser-setup.ts";
import { HOME_JOIN_SCAN } from "./invite-qr-texts.ts";

export const inviteShareTitle = (name: string): string => (name.trim() ? "Invite for " + name.trim() : "Invite ready");
export const INVITE_SHARE_LEAD = "Tell the new member to do this:";
export const INVITE_SHARE_INSTALL = "Install Mesh Town";
/** The "Install" section of the site: it opens the tab for the system of the new member. */
export const INVITE_SHARE_INSTALL_URL = "https://mesh-town.github.io/#install";
export const INVITE_SHARE_OPEN = "Open it. Choose “Join with an invite”.";
export const INVITE_SHARE_PASTE = "Paste the invite into “" + HOME_JOIN_FIELD_LABEL + "”.";
export const INVITE_SHARE_SCAN = "On Android, tap “" + HOME_JOIN_SCAN + "”. Point the camera here.";
export const INVITE_SHARE_SCAN_APP = "In the phone app, tap “" + HOME_JOIN_SCAN + "”. Point the camera here.";
export const inviteShareScan = (): string => (inAppPage() ? INVITE_SHARE_SCAN_APP : INVITE_SHARE_SCAN);
export const INVITE_SHARE_NOTE = "The invite works once and is valid for 24 hours. Send it only to this person.";
export const INVITE_SHARE_GROUP = "How to send the invite";
export const INVITE_SHARE_AS_TEXT = "Text";
export const INVITE_SHARE_AS_QR = "QR code";
export const INVITE_SHARE_SEND = "Share invite…";
export const INVITE_SHARE_COPY = "Copy with instructions";
export const INVITE_SHARE_COPY_BARE = "Copy invite";

/** The message "Copy" puts in the clipboard: what the new member needs, in one piece. */
export const inviteShareMessage = (install: string, invite: string): string => [
  "Join my private group in Mesh Town.",
  "1. Install Mesh Town: " + install,
  "2. Open Mesh Town. Choose \u201cJoin with an invite\u201d.",
  "The invite works once and is valid for 24 hours.",
  "3. Paste this invite:",
  invite,
].join("\n");
export const INVITE_SHARE_COPIED = "Copied";
export const INVITE_SHARE_MANUAL = "Select and copy it by hand";
export const INVITE_SHARE_CLOSE = "Done";
