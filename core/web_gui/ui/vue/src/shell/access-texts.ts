/* Texts of the strip about access from the local network. */

import { PAGE_NOT_ENCRYPTED } from "../settings/settings-texts.ts";

export const ACCESS_BANNER_TEXT = "Devices in your local network can open the sign-in window of this page. Without the password, they can't sign in. " + PAGE_NOT_ENCRYPTED;
export const ACCESS_ONLY_HERE = "Allow this computer only";
export const ACCESS_KEEP_LAN = "Keep the local network";
export const ACCESS_LATER = "You can change this later in \"Settings\".";

export const accessSaveError = (reason: string): string => "Couldn't save the choice: " + reason + ".";
