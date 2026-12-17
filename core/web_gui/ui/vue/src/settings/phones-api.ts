/* Client of the phone keys API: `GET /api/shadowsocks` and `/api/shadowsocks/keys…`, with the town access of a phone. The link and the QR code are secrets:
 * the caller shows them at once and does not store them. */

import type { ApiFn } from "../core/api.ts";
import { isObj, num } from "../core/raw.ts";
import { errReason } from "../common/words.ts";
import { PHONES_KEY_FILE } from "./phones-texts.ts";

export interface Phone {
  name: string;
  created_at: number;
  member: boolean;
}

export interface PhoneLink {
  name: string;
  link: string | null;
  qr: string | null;
}

const KEYS = "/api/shadowsocks/keys";

export async function getPhones(api: ApiFn): Promise<Phone[]> {
  const raw = await api("GET", "/api/shadowsocks");
  const keys = isObj(raw) && Array.isArray(raw.keys) ? raw.keys : [];
  return keys.filter((k): k is Record<string, unknown> => isObj(k) && typeof k.name === "string")
    .map((k) => ({ name: String(k.name), created_at: num(k.created_at), member: k.member === true }));
}

function parseLink(raw: unknown, name: string): PhoneLink {
  const o = isObj(raw) ? raw : {};
  return {
    name: typeof o.name === "string" ? o.name : name,
    link: typeof o.link === "string" && o.link ? o.link : null,
    qr: typeof o.qr === "string" && o.qr ? o.qr : null,
  };
}

export async function addPhone(api: ApiFn, name: string): Promise<PhoneLink> {
  return parseLink(await api("POST", KEYS, { name }), name);
}

export async function phoneLink(api: ApiFn, name: string): Promise<PhoneLink> {
  return parseLink(await api("POST", KEYS + "/link", { name }), name);
}

export async function setPhoneMember(api: ApiFn, name: string, member: boolean): Promise<void> {
  await api("POST", KEYS + "/member", { name, member });
}

export async function removePhone(api: ApiFn, name: string): Promise<void> {
  await api("DELETE", KEYS, { name });
}

const SENTENCES: Record<string, string> = {
  name_used: "A phone with this name already exists.",
  key_limit: "The limit of phones is reached. Remove a phone first.",
  no_key: "This phone is not in the list any more.",
  no_storage: "There is no place to keep the phone list.",
  key_file: PHONES_KEY_FILE,
  bad_request: "The name must have 1 to 32 characters and no control characters.",
};

export function phoneErrorCode(err: unknown): string {
  return isObj(err) && typeof err.code === "string" ? err.code : "";
}

// A human sentence for a failed call: the known code first, then the node's message.
export function phoneErrorText(err: unknown): string {
  const reason = errReason(err);
  return SENTENCES[phoneErrorCode(err)] || (reason ? "Couldn't change the phones: " + reason : "Couldn't change the phones — try again");
}
