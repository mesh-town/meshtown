import { test, expect } from '../fixtures/index';
import type { Page } from '@playwright/test';

// The "Phones" card in Settings: a row of the list keeps a gap between the name, the switch and the buttons.
// The test turns on phone access and saves it, so it runs only on the demo node.

const MIN_GAP = 8;

async function addPhone(page: Page): Promise<void> {
  await page.locator('#settings-expert-details > summary').click();
  await page.locator('#field-shadowsocks-enabled').check();
  await page.locator('#field-shadowsocks-endpoint').fill('example.com:8388');
  await page.locator('#settings-save-btn').click();
  await page.locator('#phones-name').fill('My phone');
  await page.locator('#phones-add-btn').click();
  await page.locator('#phones-close').click();
}

// The free space between neighbours of one row, in CSS pixels; a neighbour on the next line counts by its vertical gap.
const gaps = (page: Page, selector: string): Promise<number[]> => page.locator(selector).evaluate((row) => {
  const boxes = [...row.children].map((el) => el.getBoundingClientRect());
  return boxes.slice(1).map((box, i) => Math.max(box.left - boxes[i].right, box.top - boxes[i].bottom));
});

test.describe('phones card', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'phone access would open a port on the node under test');

  for (const width of [1280, 390]) {
    test(`phones-card-gaps-${width}: the name, the switch and the buttons do not touch`, async ({ app, page }) => {
      await page.setViewportSize({ width, height: 900 });
      await app.tabs.open('settings');
      await addPhone(page);

      await expect(page.locator('.phone-name')).toHaveText('My phone');
      for (const row of ['.phones-item', '#settings-phones-card form']) {
        for (const gap of await gaps(page, row)) expect.soft(gap, `a gap in ${row}`).toBeGreaterThanOrEqual(MIN_GAP);
      }
      const card = page.locator('#settings-phones-card');
      expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth), 'the card does not scroll sideways').toBeLessThanOrEqual(0);
    });
  }
});
