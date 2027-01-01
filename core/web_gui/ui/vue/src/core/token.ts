/* The access token in sessionStorage. Only the phone app keeps it: `login/token-exchange.ts` puts the token from the
 * address there, and "Replace" puts the new one. A computer page signs in with a session cookie. */

export const TOKEN_KEY = "meshtown.token";

type TokenStorage = Pick<Storage, "getItem" | "setItem">;

export function getToken(storage: TokenStorage = sessionStorage): string {
  try {
    return storage.getItem(TOKEN_KEY) || "";
  } catch (err) {
    return "";
  }
}

export function setToken(token: string, storage: TokenStorage = sessionStorage): void {
  try {
    storage.setItem(TOKEN_KEY, token);
  } catch (err) {
    // storage unavailable — the token stays as it was
  }
}

// Without an argument the function reads `sessionStorage` inside `try`: a closed storage throws on access.
export function dropToken(storage?: Pick<Storage, "removeItem">): void {
  try {
    (storage ?? sessionStorage).removeItem(TOKEN_KEY);
  } catch (err) {
    // storage unavailable — there was no token in it anyway
  }
}
