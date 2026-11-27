import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures/index';

// The component gallery (`#ui-gallery`): the kit's layout guarantees, at a wide and a narrow window.

const WIDTHS = [760, 400];
const EPS = 0.5;
const MIN_GAP = 6;
const STACK_GAPS: Record<string, number> = { s: 6, m: 10, l: 16 };

interface Box { x: number; y: number; width: number; height: number }

type Resizer = { resize: (s: { width: number; height: number }) => Promise<void> };

// Runs the check at every width with the gallery open.
async function atEveryWidth(app: Resizer, page: Page, check: (width: number) => Promise<void>): Promise<void> {
  for (const width of WIDTHS) {
    await app.resize({ width, height: 900 });
    await page.evaluate(() => { location.hash = '#ui-gallery'; });
    await expect(page.locator('#ui-gallery'), 'the gallery is not shown').toBeVisible();
    await check(width);
  }
}

async function boxes(buttons: Locator): Promise<Box[]> {
  const out: Box[] = [];
  for (const b of await buttons.all()) out.push((await b.boundingBox()) as Box);
  return out;
}

// Distance between two rectangles along the axis where they are apart (negative — they overlap on both axes).
function separation(a: Box, b: Box): number {
  const dx = Math.max(a.x - (b.x + b.width), b.x - (a.x + a.width));
  const dy = Math.max(a.y - (b.y + b.height), b.y - (a.y + a.height));
  return Math.max(dx, dy);
}

test.describe('ui kit', () => {
  test('picking a tile keeps every tile box', async ({ app, page }) => {
    await atEveryWidth(app, page, async (width) => {
      for (const group of await page.locator('#ui-gallery .ui-choice').all()) {
        const buttons = group.locator('button');
        const before = await boxes(buttons);
        for (let i = 0; i < before.length; i++) {
          await buttons.nth(i).click();
          const after = await boxes(buttons);
          after.forEach((box, j) => {
            for (const k of ['x', 'y', 'width', 'height'] as const) {
              expect.soft(Math.abs(box[k] - before[j][k]), `${width}px: tile ${j} ${k} changed after picking ${i}`).toBeLessThanOrEqual(EPS);
            }
          });
        }
      }
    });
  });

  test('buttons in a group never touch', async ({ app, page }) => {
    await atEveryWidth(app, page, async (width) => {
      const containers = await page.locator('#ui-gallery .ui-choice, #ui-gallery .ui-button-row').all();
      expect(containers.length, 'groups in the gallery').toBeGreaterThanOrEqual(4);
      for (const container of containers) {
        const list = await boxes(container.locator('button'));
        for (let i = 0; i < list.length; i++) {
          for (let j = i + 1; j < list.length; j++) {
            expect.soft(separation(list[i], list[j]), `${width}px: buttons ${i} and ${j} are closer than ${MIN_GAP}px`).toBeGreaterThanOrEqual(MIN_GAP - EPS);
          }
        }
      }
    });
  });

  test('stack children use one gap', async ({ app, page }) => {
    await atEveryWidth(app, page, async (width) => {
      const stacks = await page.locator('#ui-gallery .ui-stack').all();
      expect(stacks.length, 'stacks in the gallery').toBeGreaterThan(0);
      for (const stack of stacks) {
        const size = (await stack.getAttribute('class'))?.match(/ui-stack--(\w)/)?.[1] ?? '';
        const list = await boxes(stack.locator(':scope > *'));
        for (let i = 1; i < list.length; i++) {
          const gap = list[i].y - (list[i - 1].y + list[i - 1].height);
          expect.soft(Math.abs(gap - STACK_GAPS[size]), `${width}px: gap before child ${i} of stack ${size}: ${gap}`).toBeLessThanOrEqual(EPS);
        }
      }
    });
  });

  test('step strip keeps one row height', async ({ app, page }) => {
    await atEveryWidth(app, page, async (width) => {
      const items = page.locator('#ui-gallery .ui-steps__item > *');
      await expect(items, 'steps in the gallery strip').toHaveCount(4);
      const list = await boxes(items);
      for (const box of list) {
        expect.soft(Math.abs(box.height - list[0].height), `${width}px: step height ${box.height} differs from ${list[0].height}`).toBeLessThanOrEqual(EPS);
      }
      for (let i = 0; i < list.length; i++) {
        for (let j = i + 1; j < list.length; j++) {
          expect.soft(separation(list[i], list[j]), `${width}px: steps ${i} and ${j} overlap`).toBeGreaterThanOrEqual(-EPS);
        }
      }
    });
  });
});
