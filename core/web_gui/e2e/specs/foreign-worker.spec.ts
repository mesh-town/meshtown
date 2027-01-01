import { test, expect } from '../fixtures/index';
import { AppShell } from '../pages/app-shell';

const FOREIGN_PAGE = '<!doctype html><link rel="icon" href="data:,"><p>Foreign page</p>';
// Answers each page load with the foreign page.
const FOREIGN_WORKER = `
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("fetch", (event) => {
  if (event.request.mode === "navigate")
    event.respondWith(new Response(${JSON.stringify(FOREIGN_PAGE)}, { headers: { "content-type": "text/html" } }));
});
`;

test('139-foreign-worker: a service worker that another program left on the page port is removed, and the next visit shows the page of the node', async ({
  page,
  context,
  target,
  // The listeners of the console fixture must be in place before the page opens.
  consoleLog,
}) => {
  void consoleLog;
  const home = `${target.origin}/`;
  // Another program answers on the port: a context route, because a page route does not see the worker script.
  await context.route(home, (route) => route.fulfill({ contentType: 'text/html', body: FOREIGN_PAGE }));
  await context.route(`${home}sw.js`, (route) => route.fulfill({ contentType: 'text/javascript', body: FOREIGN_WORKER }));
  await page.goto(home);
  await page.evaluate(async () => {
    await navigator.serviceWorker.register('/sw.js');
    await navigator.serviceWorker.ready;
  });
  // The node is on the port again.
  await context.unrouteAll();

  const first = await page.goto(home);
  expect(first?.fromServiceWorker(), 'the first visit goes to the foreign worker').toBe(true);
  await expect
    .poll(() => page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length), {
      message: 'service worker registrations',
    })
    .toBe(0);

  const document = page.waitForResponse((r) => r.request().isNavigationRequest());
  const script = page.waitForResponse((r) => new URL(r.url()).pathname === '/bundle/app.js');
  await new AppShell(page).open(target.origin, target.token);
  expect((await document).fromServiceWorker(), 'the second visit').toBe(false);
  expect((await script).fromServiceWorker(), 'app.js').toBe(false);
  expect(new URL((await script).url()).search, 'app.js has the value of this start').toMatch(/^\?r=[0-9a-f]{16}$/);
});
