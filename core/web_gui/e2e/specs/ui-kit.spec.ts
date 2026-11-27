import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures/index';
import { NetSubTabs } from '../pages/net-subtabs';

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

interface Measured { stacks: number; gaps: { size: string; gap: number; text: string }[]; rows: { a: Box; b: Box; text: string }[] }

// Gaps between visible children of every `.ui-stack` and the button pairs of every `.ui-button-row`, inside the visible `.card`s.
async function measure(page: Page): Promise<Measured> {
  return page.evaluate(() => {
    const shown = (el: Element): DOMRect | null => (getComputedStyle(el).display === 'none' ? null : el.getBoundingClientRect());
    const out = { stacks: 0, gaps: [] as { size: string; gap: number; text: string }[], rows: [] as { a: Box; b: Box; text: string }[] };
    for (const card of document.querySelectorAll('.card')) {
      if (!shown(card) || card.getBoundingClientRect().height === 0) continue;
      for (const stack of card.querySelectorAll('.ui-stack')) {
        if (!shown(stack) || stack.getBoundingClientRect().height === 0) continue;
        out.stacks++;
        const size = /ui-stack--(\w)/.exec(stack.className)?.[1] ?? '';
        const kids = [...stack.children].map((k) => [k, shown(k)] as const).filter((x): x is [Element, DOMRect] => !!x[1] && x[1].height > 0);
        kids.forEach(([k, r], i) => {
          if (i) out.gaps.push({ size, gap: r.top - kids[i - 1][1].bottom, text: (k.id || k.className).toString() });
        });
      }
      for (const row of card.querySelectorAll('.ui-button-row')) {
        const bs = [...row.querySelectorAll('button, a.btn')].map((b) => b.getBoundingClientRect()).filter((r) => r.width > 0);
        for (let i = 0; i < bs.length; i++) for (let j = i + 1; j < bs.length; j++) {
          out.rows.push({ a: bs[i], b: bs[j], text: row.parentElement?.id ?? '' });
        }
      }
    }
    return out;
  });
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

  test('home cards keep one gap between blocks', async ({ app, page, targetKind }) => {
    test.skip(targetKind === 'node', 'the card set depends on the demo state');
    interface Report { stacks: number; gaps: { size: string; gap: number; text: string }[]; rows: { a: Box; b: Box; text: string }[] }
    for (const width of WIDTHS) {
      await app.resize({ width, height: 900 });
      await page.evaluate(() => { location.hash = '#home'; });
      const overview = page.locator('#home-tab-main');
      await expect(overview, 'the Overview tab').toBeVisible();
      await overview.click();
      await expect(page.locator('#home-root .card').first(), 'cards on Home').toBeVisible();
      const report: Report = await page.evaluate(() => {
        const shown = (el: Element): DOMRect | null => (getComputedStyle(el).display === 'none' ? null : el.getBoundingClientRect());
        const out: Report = { stacks: 0, gaps: [], rows: [] };
        for (const card of document.querySelectorAll('#home-root .card')) {
          if (!shown(card)) continue;
          for (const stack of card.querySelectorAll('.ui-stack')) {
            out.stacks++;
            const size = /ui-stack--(\w)/.exec(stack.className)?.[1] ?? '';
            const kids = [...stack.children].map((k) => [k, shown(k)] as const).filter((x): x is [Element, DOMRect] => !!x[1] && x[1].height > 0);
            kids.forEach(([k, r], i) => {
              if (i) out.gaps.push({ size, gap: r.top - kids[i - 1][1].bottom, text: (k.id || k.className).toString() });
            });
          }
          for (const row of card.querySelectorAll('.ui-button-row')) {
            const bs = [...row.querySelectorAll('button, a.btn')].map((b) => b.getBoundingClientRect()).filter((r) => r.width > 0);
            for (let i = 0; i < bs.length; i++) for (let j = i + 1; j < bs.length; j++) {
              out.rows.push({ a: bs[i], b: bs[j], text: row.parentElement?.id ?? '' });
            }
          }
        }
        return out;
      });
      expect(report.stacks, `${width}px: stacks inside the Home cards`).toBeGreaterThan(0);
      for (const g of report.gaps) {
        expect.soft(Math.abs(g.gap - STACK_GAPS[g.size]), `${width}px: gap before ${g.text} in a ${g.size} stack: ${g.gap}`).toBeLessThanOrEqual(EPS);
      }
      for (const r of report.rows) {
        expect.soft(separation(r.a, r.b), `${width}px: buttons of a row in ${r.text} are closer than ${MIN_GAP}px`).toBeGreaterThanOrEqual(MIN_GAP - EPS);
      }
    }
  });

  test('settings and peers keep one gap between blocks', async ({ app, page, targetKind }) => {
    test.skip(targetKind === 'node', 'the card set depends on the demo state');
    const subs = new NetSubTabs(page);
    for (const width of WIDTHS) {
      await app.resize({ width, height: 900 });
      const views: [string, () => Promise<void>][] = [
        ['settings', async () => { await app.tabs.open('settings'); await expect(page.locator('#settings-net-card')).toBeVisible(); await page.locator('#settings-expert-details > summary').click(); }],
        ['members', async () => { await app.tabs.open('peers'); await subs.open('members'); await expect(page.locator('#peers-list')).toBeVisible(); }],
        ['device', async () => { await app.tabs.open('peers'); await subs.open('device'); await expect(page.locator('#you-block')).toBeVisible(); }],
      ];
      for (const [name, open] of views) {
        await open();
        const report = await measure(page);
        expect(report.stacks, `${width}px ${name}: stacks inside the cards`).toBeGreaterThan(0);
        for (const g of report.gaps) {
          expect.soft(Math.abs(g.gap - STACK_GAPS[g.size]), `${width}px ${name}: gap before ${g.text} in a ${g.size} stack: ${g.gap}`).toBeLessThanOrEqual(EPS);
        }
        for (const r of report.rows) {
          expect.soft(separation(r.a, r.b), `${width}px ${name}: buttons of a row in ${r.text} are closer than ${MIN_GAP}px`).toBeGreaterThanOrEqual(MIN_GAP - EPS);
        }
      }
    }
  });

  test('remaining sections keep one gap between blocks', async ({ app, page, targetKind }) => {
    test.skip(targetKind === 'node', 'the card set depends on the demo state');
    const subs = new NetSubTabs(page);
    for (const width of WIDTHS) {
      await app.resize({ width, height: 900 });
      const views: [string, () => Promise<void>][] = [
        ['services', async () => { await app.tabs.open('peers'); await subs.open('services'); await expect(page.locator('#ports-own-tbody')).toBeAttached(); }],
        ['domains', async () => { await app.tabs.open('domains'); await expect(page.locator('#domain-add-btn')).toBeVisible(); }],
        ['log', async () => { await app.tabs.open('log'); await expect(page.locator('#logwin')).toBeVisible(); }],
        ['network', async () => { await app.tabs.open('network'); await expect(page.locator('#diagnostics-root')).toBeVisible(); }],
      ];
      for (const [name, open] of views) {
        await open();
        const report = await measure(page);
        expect(report.stacks, `${width}px ${name}: stacks inside the cards`).toBeGreaterThan(0);
        for (const g of report.gaps) {
          expect.soft(Math.abs(g.gap - STACK_GAPS[g.size]), `${width}px ${name}: gap before ${g.text} in a ${g.size} stack: ${g.gap}`).toBeLessThanOrEqual(EPS);
        }
        for (const r of report.rows) {
          expect.soft(separation(r.a, r.b), `${width}px ${name}: buttons of a row in ${r.text} are closer than ${MIN_GAP}px`).toBeGreaterThanOrEqual(MIN_GAP - EPS);
        }
      }
    }
  });

  test('hidden stack takes no space', async ({ app, page, targetKind }) => {
    test.skip(targetKind === 'node', 'the card set depends on the demo state');
    await app.tabs.open('settings');
    await expect(page.locator('#settings-net-card')).toBeVisible();
    const slot = page.locator('#settings-conflict-slot');
    await expect(slot).toHaveClass(/ui-stack/);
    await expect(slot).toHaveAttribute('hidden', '');
    expect((await slot.boundingBox())?.height ?? 0, 'height of the hidden conflict slot').toBe(0);
  });
});
