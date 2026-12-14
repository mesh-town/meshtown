import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures/index';
import { NetSubTabs } from '../pages/net-subtabs';

const SITE = 'blog.example';
const GUEST_SITE = 'wiki.corp.example';

/** The card "Sites I share" (the host form and its table). */
const hostCard = (page: Page): Locator => page.locator('.ui-card').filter({ has: page.getByRole('heading', { name: 'Sites I share' }) });
/** The card "Sites shared with you" (the table of the guest). */
const guestCard = (page: Page): Locator => page.locator('.ui-card').filter({ has: page.getByRole('heading', { name: 'Sites shared with you' }) });
const ownRow = (page: Page, name: string): Locator => page.locator(`[data-site-row="${name}"]`);
const guestRow = (page: Page, name: string): Locator => page.locator('[data-site-net-row]').filter({ hasText: name });

async function openServices(page: Page, app: { tabs: { open(s: 'peers'): Promise<boolean> } }): Promise<void> {
  await app.tabs.open('peers');
  await new NetSubTabs(page).open('services');
}

test('sites-share: a shared name shows as a row; "Stop sharing" removes it', async ({ app, page }) => {
  await openServices(page, app);
  const card = hostCard(page);

  await test.step('the form asks for an audience: no choice, no row', async () => {
    await card.locator('#site-add-name').fill(SITE);
    await card.locator('#site-add-btn').click();
    await expect.soft(card.locator('#site-add-error')).toHaveText('Choose who can open the site.');
    await expect.soft(ownRow(page, SITE)).toHaveCount(0);
  });

  await test.step('with "All members" the row appears with its ports', async () => {
    await card.locator('#site-add-audience-all').check();
    await card.locator('#site-add-btn').click();
    await expect(ownRow(page, SITE)).toBeVisible();
    await expect.soft(ownRow(page, SITE)).toContainText('443, 80');
  });

  await test.step('"Stop sharing" removes the row', async () => {
    await ownRow(page, SITE).locator(`[data-site-stop="${SITE}"]`).click();
    await expect(ownRow(page, SITE)).toHaveCount(0);
  });
});

test('sites-use: "Use" asks first; "Stop using" returns the row to "Use" (demo)', async ({ app, page, targetKind }) => {
  test.skip(targetKind === 'node', 'the site of a member is a web_demo stub fixture; a real node has none');
  await openServices(page, app);
  const row = guestRow(page, GUEST_SITE);
  const use = row.getByRole('button', { name: 'Use', exact: true });

  await test.step('"Use" opens the question that names the site and the member', async () => {
    await use.click();
    await expect.soft(page.locator('#confirm-title')).toHaveText(`Use ${GUEST_SITE}?`);
    await expect.soft(page.locator('#confirm-body')).toContainText('peer-one');
  });

  await test.step('"Cancel" changes nothing', async () => {
    await page.locator('#member-confirm-cancel').click();
    await expect.soft(use).toBeVisible();
  });

  await test.step('"Use" and the answer yes: the row says "Stop using" and tells to restart the browser', async () => {
    await use.click();
    await page.locator('#member-confirm-yes').click();
    await expect(row.getByRole('button', { name: 'Stop using', exact: true })).toBeVisible();
    await expect.soft(row).toContainText('If the browser does not open this site, restart the browser.');
  });

  await test.step('"Stop using" returns the row to "Use"', async () => {
    await row.getByRole('button', { name: 'Stop using', exact: true }).click();
    await expect(use).toBeVisible();
  });
});

test('sites-narrow-375: at 375 both cards stay inside the screen', async ({ app, page }) => {
  await app.resize({ width: 375, height: 900 });
  await openServices(page, app);
  for (const [label, card] of [['Sites I share', hostCard(page)], ['Sites shared with you', guestCard(page)]] as const) {
    await test.step(`the card "${label}" is not wider than the screen`, async () => {
      await expect(card).toBeVisible();
      const m = await card.evaluate((el) => ({ right: el.getBoundingClientRect().right, width: window.innerWidth }));
      expect.soft(m.right, `the card "${label}" goes beyond the screen`).toBeLessThanOrEqual(m.width);
    });
  }

  await test.step('the page has no sideways scroll', async () => {
    const m = await page.evaluate(() => ({ scroll: document.documentElement.scrollWidth, width: window.innerWidth }));
    expect.soft(m.scroll, 'the page scrolls sideways').toBeLessThanOrEqual(m.width);
  });
});
