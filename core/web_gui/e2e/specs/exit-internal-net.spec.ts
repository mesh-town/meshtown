import { test, expect } from '../fixtures/index';
import type { Page } from '@playwright/test';

// The field "Internal network for exit users" in Settings → Advanced: the entries are saved to the config and survive a reload.

const AREA = '#you-exit-internal';
const SAVE = '#you-exit-internal-save';
const STATUS = '#you-exit-internal-status';
const SAVED = 'Saved';
const ENTRIES = ['wiki.corp.example', '10.20.0.0/16'];

// The field is in Settings → Advanced, a closed block: open it first.
async function openAdvanced(app: { tabs: { open(name: 'settings'): Promise<unknown> } }, page: Page): Promise<void> {
  await app.tabs.open('settings');
  const details = page.locator('#settings-expert-details');
  if (!(await details.evaluate((el) => (el as HTMLDetailsElement).open))) await details.locator('summary').click();
}

test('exit-internal-net-save: entries are saved and still shown after a reload', async ({ app, page }) => {
  await openAdvanced(app, page);
  await expect(page.locator(AREA)).toBeVisible();

  await test.step('when two entries are typed and saved, then the page says it is saved', async () => {
    await page.locator(AREA).fill(` ${ENTRIES[0]} \n\n${ENTRIES[1]}`);
    await page.locator(SAVE).click();
    await expect.soft(page.locator(STATUS)).toHaveText(SAVED);
  });

  await test.step('when the page is reloaded, then the same entries are shown one per line', async () => {
    await page.reload();
    await openAdvanced(app, page);
    await expect.soft(page.locator(AREA)).toHaveValue(ENTRIES.join('\n'));
  });
});
