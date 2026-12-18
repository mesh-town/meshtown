/* An invite handed to the page in the address (`?invite=mesh-invite…`), e.g. by the Android app after "Share".
 * Pure functions: the field is filled in, never submitted, and the address is cleaned afterwards. */

// The invite from a query string; empty when absent or when the value is not an invite.
export function inviteFromSearch(search: string): string {
  const value = new URLSearchParams(search).get("invite");
  const text = value === null ? "" : value.trim();
  const lower = text.toLowerCase();
  return lower.startsWith("mesh-invite") ? lower : "";
}

// The same address without the `invite` parameter.
export function withoutInvite(search: string, path: string, hash: string): string {
  const params = new URLSearchParams(search);
  params.delete("invite");
  const rest = params.toString();
  return path + (rest ? "?" + rest : "") + hash;
}

/** The distinct invites inside a pasted text, lower case, in order of appearance. */
export function invitesIn(text: string): string[] {
  const found = text.toLowerCase().match(/mesh-invite[a-z0-9-]*/g) ?? [];
  return [...new Set(found)];
}

/** A whole invite message gives its one invite; a bare code, a word key and a message with two different invites stay as typed. */
export function inviteFromMessage(text: string): string {
  const trimmed = text.trim();
  const found = invitesIn(trimmed);
  return /\s/.test(trimmed) && found.length === 1 ? found[0] : trimmed;
}

/** A pasted text that holds two different invites: the form refuses it. */
export const hasManyInvites = (text: string): boolean => invitesIn(text).length > 1;
