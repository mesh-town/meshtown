/* The access token in "Settings": replace, show and hide. The phone app keeps the new token in storage; a computer
 * page keeps it only in the form, until the page is loaded again. */

import type { TokenRotateResponse } from "../core/api-types.ts";
import { errReason, failText, upperFirst } from "../common/words.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { resolveSettingsDeps, say } from "./settings-actions.ts";
import type { SettingsDeps, SettingsForm } from "./settings-actions.ts";
import { SETTINGS_CONFIRM_ROTATE, SETTINGS_FAIL_ROTATE, SETTINGS_TOKEN_ROTATED } from "./settings-texts.ts";

export async function rotateToken(form: SettingsForm, deps: Partial<SettingsDeps>): Promise<boolean> {
  const d = resolveSettingsDeps(deps);
  if (!d.confirm(SETTINGS_CONFIRM_ROTATE)) return false;
  try {
    const res = await d.api<TokenRotateResponse | null>("POST", "/api/token/rotate", {});
    return applyRotated(form, d, res);
  } catch (err) {
    return rotateFailed(form, err); // the token stays the same
  }
}

// The node's message already starts with "token not changed: …" — only the capital letter is needed.
function rotateFailed(form: SettingsForm, err: unknown): boolean {
  const reason = errReason(err);
  say(form, reason ? upperFirst(reason) : failText(SETTINGS_FAIL_ROTATE, null), "field-error-text");
  return false;
}

function applyRotated(form: SettingsForm, deps: SettingsDeps, res: TokenRotateResponse | null): boolean {
  if (!res || !res.token) return rotateFailed(form, null);
  if (inAppPage()) deps.setToken(res.token);
  form.newToken = res.token;
  form.token = res.token;
  form.tokenRevealed = true;
  say(form, SETTINGS_TOKEN_ROTATED, "saved");
  return true;
}

// The token the page can show; empty — there is nothing to show.
export function knownToken(form: SettingsForm, deps: Partial<SettingsDeps>): string {
  return form.newToken || resolveSettingsDeps(deps).getToken();
}

export function toggleToken(form: SettingsForm, deps: Partial<SettingsDeps>): void {
  form.tokenRevealed = !form.tokenRevealed;
  form.token = form.tokenRevealed ? knownToken(form, deps) : "";
}
