import { test, expect } from '../fixtures/index';
import { AppShell } from '../pages/app-shell';

// Two poll cycles (2 s each) with a margin.
const POLL_TIMEOUT_MS = 12000;

test('138-no-token-in-storage: after sign-in by the permanent token, the token is not in sessionStorage, localStorage or request headers', async ({
  page,
  target,
  // The listeners of the console fixture must be in place before the page opens.
  consoleLog,
}) => {
  void consoleLog;
  const headers: string[] = [];
  let polls = 0;
  page.on('request', (r) => {
    headers.push(JSON.stringify(r.headers()));
    if (new URL(r.url()).pathname === '/api/overview') polls++;
  });
  await new AppShell(page).open(target.origin, target.token);
  await expect.poll(() => polls, { timeout: POLL_TIMEOUT_MS }).toBeGreaterThanOrEqual(2);

  const stored = await page.evaluate(() => JSON.stringify([{ ...sessionStorage }, { ...localStorage }]));
  expect(stored, 'the token in storage').not.toContain(target.token);
  expect(headers.filter((h) => h.includes(target.token)), 'the token in a request header').toEqual([]);
});
