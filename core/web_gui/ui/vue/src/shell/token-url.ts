/* The token from the page address: removed before the app is created,
 * so that the sections already see the clean address when mounted. */

// `?token=…` from the address → `{ token, cleanUrl }` (path + other search + hash); without a token — `null`.
export function takeTokenFromUrl(href: string): { token: string; cleanUrl: string } | null {
  const url = new URL(href);
  const token = url.searchParams.get("token");
  if (!token) return null;
  url.searchParams.delete("token");
  return { token, cleanUrl: url.pathname + url.search + url.hash };
}
