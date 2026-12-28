import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures/index';
import { patchMainState } from '../helpers/overview-route';

// TV mode: the TV app adds `MeshTownTV` to the user agent. The page gets the class `tv` on <html>,
// tabs as a strip on top (the window is 700 px wide), no links to the outside, and an arrow on the exit tiles
// moves the focus without a change of the exit.

const TV = { width: 700, height: 540 };
const TV_UA = 'Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android MeshTownTV';
const MANY = 4;
const STRIP_MAX_HEIGHT = 60;

interface DemoPeer {
  id: string;
  id_full: string;
  name?: string | null;
  self?: boolean;
  exit?: boolean;
  online?: boolean;
}

async function withManyExits(page: Page): Promise<void> {
  await patchMainState(page, (body: { peers?: DemoPeer[] }) => {
    const peers = body.peers ?? [];
    const base = peers.find((p) => !p.self) ?? ({ id: 'x', id_full: 'x', online: true } as DemoPeer);
    const extra = Array.from({ length: MANY }, (_, i) => {
      const full = String(i + 1).padStart(2, '0') + 'ab'.repeat(31);
      return { ...base, id: full.slice(0, 8), id_full: full, name: `tile-${i + 1}`, exit: true, online: true, self: false };
    });
    return { ...body, peers: [...peers, ...extra] };
  });
}

// The TV WebView moves the focus by spatial navigation; Chromium needs the flag for the same.
test.use({ launchOptions: { args: ['--enable-spatial-navigation'] } });

test.describe('TV mode', () => {
  test.use({ userAgent: TV_UA, viewport: TV });

  test('the page has the class tv and the tabs stand in a strip on top', async ({ page, app, target }) => {
    await app.open(target.origin, target.token);
    await expect(page.locator('html')).toHaveClass(/\btv\b/);
    const strip = await page.locator('#tabs').boundingBox();
    expect(strip).not.toBeNull();
    expect(strip!.y).toBeLessThan(STRIP_MAX_HEIGHT);
    expect(strip!.height).toBeLessThan(STRIP_MAX_HEIGHT);
    expect(strip!.width).toBeGreaterThan(TV.width / 2);
  });

  test('no link to the outside is visible', async ({ page, app, target }) => {
    await app.open(target.origin, target.token);
    await expect(page.locator('html')).toHaveClass(/\btv\b/);
    await expect(page.locator('a[target="_blank"]:visible')).toHaveCount(0);
  });

  test('the arrow down on the exit tiles does not change the exit', async ({ page, app, target }) => {
    await withManyExits(page);
    await app.open(target.origin, target.token);
    const radios = page.locator('#exit-list input.exit-choice');
    await expect(radios.nth(MANY - 1)).toBeAttached();
    const selected = page.locator('#exit-list input[type="radio"]:checked');
    const before = await selected.evaluate((el) => (el as HTMLInputElement).value);
    await radios.first().focus();
    for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowDown');
    await expect(selected).toHaveCount(1);
    expect(await selected.evaluate((el) => (el as HTMLInputElement).value)).toBe(before);
  });

  test('the remote reaches the exit tiles and OK picks one', async ({ page, app, target }) => {
    await withManyExits(page);
    await app.open(target.origin, target.token);
    const tiles = page.locator('#exit-list label.exit-tile');
    await expect(tiles.nth(MANY)).toBeAttached();
    const selected = page.locator('#exit-list input[type="radio"]:checked');
    const before = await selected.evaluate((el) => (el as HTMLInputElement).value);
    await page.locator('.ring-mark').focus();
    await page.keyboard.press('ArrowDown');
    await expect(page.locator('label.exit-tile:focus')).toHaveCount(1);
    const firstTile = tiles.filter({ has: page.locator('input.exit-choice') }).first();
    await firstTile.focus();
    await page.keyboard.press('ArrowRight');
    await expect(page.locator('#exit-list label.exit-tile:focus')).toHaveCount(1);
    await expect(firstTile).not.toBeFocused();
    expect(await selected.evaluate((el) => (el as HTMLInputElement).value)).toBe(before);
    // The node saves only a real member: the added tiles have made-up ids, and the grouped list may put one first.
    const id = await tiles.locator('input.exit-choice:not(:checked):not(:disabled):not([data-id$="abab"])').first().getAttribute('data-id');
    const pick = page.locator(`#exit-list input.exit-choice[data-id="${id}"]`);
    await pick.locator('xpath=..').focus();
    await page.keyboard.press('Enter');
    await expect(pick).toBeChecked();
  });

  test('the remote turns the log access on and off, and an arrow does not change who reads', async ({ page, app, target }) => {
    await app.open(target.origin, target.token);
    await page.locator('#tab-about').click();
    const toggle = page.locator('#about-log-readers-main');
    const all = page.locator('#about-log-main-audience-all');
    const chosen = page.locator('#about-log-main-audience-nodes');
    // The switch is off until the settings are loaded, and during a save. After the save the focus is back.
    await expect(toggle).toBeVisible();
    await expect(toggle).toBeEnabled();
    await toggle.focus();
    await expect(toggle).toBeFocused();
    const saved = page.waitForResponse((r) => r.request().method() === 'PUT');
    await page.keyboard.press('Space');
    await saved;
    await expect(chosen).toBeChecked();
    await expect(toggle).toBeEnabled();
    await expect(toggle).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(all).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(chosen).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('ArrowUp');
    await expect(toggle).toBeFocused();
    await expect(chosen).toBeChecked();
    await page.keyboard.press('Space');
    await expect(toggle).not.toBeChecked();
    await expect(chosen).toHaveCount(0);
  });

  // The arrows of the remote skip a field with opacity 0, and the field of a switch lies under its picture.
  test('the arrow down reaches the switch of the log access', async ({ page, app, target }) => {
    await app.open(target.origin, target.token);
    await page.locator('#tab-about').click();
    const toggle = page.locator('#about-log-readers-main');
    const check = page.locator('#about-check');
    await expect(check).toBeVisible();
    await expect(toggle).toBeEnabled();
    await check.focus();
    await expect(check).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(toggle).toBeFocused();
  });
});
