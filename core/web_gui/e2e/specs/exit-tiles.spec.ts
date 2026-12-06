import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures/index';
import { patchMainState } from '../helpers/overview-route';

// The exit choice is a grid of equal tiles: the tiles of a town stand in a row and wrap to the next row.
// Tiles are at least 160 px wide: 4 in a row at 1100 px, 2 at 760 px (the list is 462 px wide there), 2 at 390 px. The radio dot is invisible.
// Layout is measured in a real browser; the demo members are cloned so that a town has five exits.

interface DemoPeer {
  id: string;
  id_full: string;
  name?: string | null;
  self?: boolean;
  exit?: boolean;
  online?: boolean;
}

const MANY = 5;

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

const tiles = (page: Page): Locator => page.locator('#exit-list .exit-tile');
const candidateTiles = (page: Page): Locator => page.locator('#exit-list .exit-tiles[data-slot] .exit-tile');

// Tiles of the first row: those with the same top as the first tile.
async function perRow(loc: Locator): Promise<number> {
  const all = await boxes(loc);
  return all.filter((b) => Math.abs(b.y - all[0]!.y) <= 1).length;
}

async function boxes(loc: Locator) {
  const out = [];
  for (const t of await loc.all()) {
    const b = await t.boundingBox();
    if (b) out.push(b);
  }
  return out;
}

// The page clips horizontal overflow (`overflow-x: clip`), so scrollWidth alone does not see a tile past the edge.
const noScroll = (page: Page) =>
  page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const tilesFit = [...document.querySelectorAll('#exit-list .exit-tile')].every((t) => t.getBoundingClientRect().right <= width + 0.5);
    return tilesFit && document.documentElement.scrollWidth <= width;
  });

test.describe('exit tiles', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'a single node, no other members');

  test.describe('wide', () => {
    test.use({ viewport: { width: 1100, height: 900 } });

    test('tiles of a town share a row: the first two tiles have one top and different left edges', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      await expect(candidateTiles(page).nth(1)).toBeVisible();
      const [a, b] = await boxes(candidateTiles(page));
      expect(Math.abs(a!.y - b!.y), `tops ${a!.y} ${b!.y}`).toBeLessThanOrEqual(1);
      expect(b!.x, 'left edges differ').toBeGreaterThan(a!.x + 100);
    });

    test('four tiles stand in a row at 1100 px', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      await expect(candidateTiles(page).nth(MANY - 1)).toBeVisible();
      expect(await perRow(candidateTiles(page))).toBe(4);
    });

    test('the radio dot is hidden, the tile shows the focus', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      const radio = page.locator('#exit-list input.exit-choice').first();
      await expect(radio).toBeAttached();
      expect(await radio.evaluate((el) => getComputedStyle(el).opacity)).toBe('0');
      const checked = page.locator('#exit-list input[type="radio"]:checked');
      await checked.focus();
      await page.keyboard.press('Shift+Tab');
      await page.keyboard.press('Tab');
      const tile = page.locator('#exit-list .exit-tile:has(input:focus-visible)');
      await expect(tile).toHaveCount(1);
      expect(await tile.evaluate((el) => getComputedStyle(el).outlineStyle)).not.toBe('none');
    });

    test('picking a tile keeps every tile box', async ({ page, app, api, target }) => {
      // Pick a real demo member: the demo refuses an exit it does not know, and the choice would roll back.
      const state = await api.getJson<{ peers?: DemoPeer[] }>('/api/state');
      const real = (state.body?.peers ?? []).find((p) => !p.self && p.exit);
      test.skip(!real, 'no exit member in the demo');
      await withManyExits(page);
      await app.open(target.origin, target.token);
      const radio = page.locator(`#exit-list input.exit-choice[data-id="${real!.id_full}"]`);
      await expect(radio).toBeVisible();
      const before = await boxes(tiles(page));
      await page.locator('#exit-list .exit-tile').filter({ has: page.locator(`input[data-id="${real!.id_full}"]`) }).click();
      await expect(radio).toBeChecked();
      const after = await boxes(tiles(page));
      expect(after).toEqual(before);
    });
  });

  test.describe('medium', () => {
    test.use({ viewport: { width: 760, height: 900 } });

    test('tiles wrap to the next row: a tile stands below the first one, no horizontal scroll', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      await expect(candidateTiles(page).nth(MANY - 1)).toBeVisible();
      const all = await boxes(candidateTiles(page));
      const first = all[0]!;
      expect(all.some((b) => b.y > first.y + 10), `tops ${all.map((b) => b.y)}`).toBe(true);
      expect(await perRow(candidateTiles(page))).toBe(2);
      expect(await noScroll(page)).toBe(true);
    });
  });

  test.describe('phone', () => {
    test.use({ viewport: { width: 390, height: 844 } });

    test('two tiles share a row on a phone: tiles stay inside the list, no horizontal scroll', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      await expect(candidateTiles(page).nth(MANY - 1)).toBeVisible();
      expect(await perRow(candidateTiles(page))).toBe(2);
      const all = await boxes(tiles(page));
      const list = (await page.locator('#exit-list').boundingBox())!;
      for (const [i, b] of all.entries()) {
        expect(b.x, `left edge of tile ${i}`).toBeGreaterThanOrEqual(list.x - 1);
        expect(b.x + b.width, `right edge of tile ${i}`).toBeLessThanOrEqual(list.x + list.width + 1);
      }
      expect(await noScroll(page)).toBe(true);
    });
  });

  test.describe('narrowest', () => {
    test.use({ viewport: { width: 320, height: 700 } });

    test('nothing passes the window edge at 320 px', async ({ page, app, target }) => {
      await withManyExits(page);
      await app.open(target.origin, target.token);
      await expect(candidateTiles(page).nth(MANY - 1)).toBeVisible();
      expect(await noScroll(page)).toBe(true);
    });
  });

  test.describe('two towns', () => {
    test.use({ viewport: { width: 1100, height: 900 }, targetFlags: { extraArgs: ['--nets', '2'] } });

    test('towns stack one under another: the second title is below every tile of the first', async ({ page, app, target }) => {
      await app.open(target.origin, target.token);
      const titles = page.locator('#exit-list .exit-group-title');
      await expect(titles).toHaveCount(2);
      const second = (await titles.nth(1).boundingBox())!;
      const slot = await titles.first().getAttribute('data-slot');
      const firstTiles = await boxes(page.locator(`#exit-list .exit-tiles[data-slot="${slot}"] .exit-tile`));
      for (const b of firstTiles) {
        expect(second.y, 'second title is below the first town').toBeGreaterThanOrEqual(b.y + b.height);
      }
    });
  });
});
