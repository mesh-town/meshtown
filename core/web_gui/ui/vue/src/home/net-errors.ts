/* What the join and create forms say when the node refuses: one reading of the error body for "Join" and for "Add another network". */

import type { ApiErrorLike } from "../core/api.ts";
import { failText, upperFirst } from "../common/words.ts";
import type { JoinForm } from "./join-actions.ts";
import { HOME_CREATE_FAILED, HOME_INVITE_INVALID } from "./home-flow-texts.ts";

/** The fields a refusal of the join and create routes may carry. */
export type ErrBody = { slot?: string; label?: string; message?: string; word?: string };

export const errBody = (err: ApiErrorLike): ErrBody => (err.body || {}) as ErrBody;

/** A bad key names the mistyped word; any other refusal is told as "Couldn't <action>: …". */
export function setInviteError(form: JoinForm, err: ApiErrorLike, action: string): void {
  const body = errBody(err);
  const invalid = err.code === "invalid_key";
  form.inviteError = { message: invalid ? body.message || HOME_INVITE_INVALID : failText(action, err), word: invalid ? body.word || null : null };
}

export function setCreateError(form: JoinForm, err: ApiErrorLike): void {
  form.labelError = upperFirst(err.message) || HOME_CREATE_FAILED;
}
