/* Texts of the "Pending invites" section, of its revoke dialog and of the line about open invites. */

import type { DialogSpec } from "./dialog-specs.ts";
import type { OpenInvite } from "./invites-api.ts";

export const INVITES_TITLE = "Pending invites";
export const INVITES_EMPTY = "No pending invites";
export const INVITES_SAVE = "Save";
export const INVITES_COPY = "Copy invite";
export const INVITES_SHOW_QR = "Show QR code";
export const labelAria = "Who this invite is for";

const issueTime = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

export const inviteOf = (unix: number): string => "Invite of " + issueTime.format(unix * 1000);
export const issuedAt = (unix: number): string => "issued " + issueTime.format(unix * 1000);
export const invitedBy = (mine: boolean, name: string | null): string => (mine ? "by you" : name ? "by " + name : "by another admin");

export const INVITES_REVOKE = "Revoke";
const named = (forWhom: string | null): string => (forWhom ? `the invite for "${forWhom}"` : "this invite");
export const revokeAria = (forWhom: string | null): string => `Revoke ${named(forWhom)}`;

export const revokeSpec = (forWhom: string | null): DialogSpec => ({
  title: `Revoke ${named(forWhom)}?`,
  body: ["Nobody can join with this invite any more. To invite this person later, make a new invite."],
  action: INVITES_REVOKE,
  danger: true,
});

/** How many invites the removal dialog names before "and N more". */
const NAMED_MAX = 3;

// For the removal dialog of `name`: the invites that still let somebody in. No invites — no line.
export function openInvitesLine(name: string, open: OpenInvite[]): string | null {
  const names = open.map((i) => (i.for_whom ? `"${i.for_whom}"` : inviteOf(i.made_unix)));
  if (names.length === 0) return null;
  if (names.length === 1) {
    return `One pending invite still works: ${names[0]}. ${name} can come back with it. If ${name} may have it, revoke it in "Pending invites".`;
  }
  const more = names.length > NAMED_MAX ? ` and ${names.length - NAMED_MAX} more` : "";
  return `Pending invites still work: ${names.slice(0, NAMED_MAX).join(", ")}${more}. ${name} can come back with one of them. Revoke the ones ${name} may have in "Pending invites".`;
}
