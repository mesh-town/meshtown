/* Token from the address before mounting: exchange for a session (`POST /api/auth/token`). The phone app keeps a
 * permanent token in `sessionStorage` for the header. A computer page keeps no token: it removes an old stored one and
 * uses the session cookie. A failed exchange is not fatal: the sign-in screen follows. */

import { dropToken, setToken } from "../core/token.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { takeTokenFromUrl } from "../shell/token-url.ts";
import type { ShellDeps } from "../shell/shell-deps.ts";
import { exchangeToken } from "./login-api.ts";
import { clearSignedOut } from "./window-sign-in.ts";

type ExchangeDeps = Pick<ShellDeps, "href" | "storage" | "replaceUrl">;

// Find out what the token was; `null` — the exchange failed and there is nothing to say.
async function viaOf(token: string): Promise<"temp" | "token" | null> {
  const res = await exchangeToken(token).catch(() => null);
  return res ? res.via : null;
}

export async function adoptAndExchangeToken(deps: ExchangeDeps): Promise<void> {
  if (!inAppPage()) dropToken(deps.storage);
  const found = takeTokenFromUrl(deps.href);
  if (!found) return;
  deps.replaceUrl(found.cleanUrl);
  clearSignedOut();
  const via = await viaOf(found.token);
  if (inAppPage() && via !== "temp") setToken(found.token, deps.storage);
}
