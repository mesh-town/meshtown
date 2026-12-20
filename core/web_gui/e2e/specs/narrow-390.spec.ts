import { test, expect } from '../fixtures/index';
import { DomainsSection } from '../pages/domains-section';
import { MembersSection } from '../pages/members-section';

const WIDTH = 390;

test('95-narrow-tabs-bar: 390×844: the strip has no horizontal overflow and no "Mesh Town" logo, four tabs and "More ▾" fit the window, the menu opens the rare sections', async ({
  app,
}) => {
  await app.resize({ width: WIDTH, height: 844 });

  await test.step('#tabs: scrollWidth <= clientWidth', async () => {
    const { scrollWidth, clientWidth } = await app.tabs.scrollMetrics();
    expect.soft(scrollWidth, '#tabs has a horizontal overflow').toBeLessThanOrEqual(clientWidth);
  });

  await test.step('no "Mesh Town" text in #tabs', async () => {
    await expect.soft(app.tabs.root, 'the logo block is still in the strip').not.toContainText('Mesh Town');
  });

  await test.step('Home, Towns, Sites, Settings and "More ▾" are inside the window', async () => {
    await expect.soft(app.tabs.moreButton, 'the "More ▾" button').toHaveText('More ▾');
    for (const section of ['home', 'peers', 'domains', 'settings'] as const) {
      await expect.soft(app.tabs.tab(section), `tab ${section} is visible`).toBeVisible();
      expect.soft(await app.right(app.tabs.tab(section)), `tab ${section} goes beyond the window`).toBeLessThanOrEqual(WIDTH);
    }
    expect.soft(await app.right(app.tabs.moreButton), 'the "More ▾" button goes beyond the window').toBeLessThanOrEqual(WIDTH);
  });

  await test.step('the menu lists Diagnostics, Log and stays inside the window', async () => {
    await app.tabs.moreButton.click();
    await expect.soft(app.tabs.menuItems, 'menu items').toHaveText(['Diagnostics', 'About']);
    expect.soft(await app.right(app.tabs.menu), 'the menu goes beyond the window').toBeLessThanOrEqual(WIDTH);
  });

  await test.step('choosing "Diagnostics" closes the menu, opens the section and renames the button', async () => {
    await app.tabs.menuItems.filter({ hasText: 'Diagnostics' }).click();
    await app.tabs.expectShown('network');
    await expect.soft(app.tabs.moreButton, 'the button is named after the section').toHaveText('Diagnostics ▾');
    await expect.soft(app.tabs.menu, 'the menu stays open after a choice').toBeHidden();
  });
});

test('96-narrow-sites-cards: 390×844: on "Sites" the page is not wider than the window and every "Remove" button is within it', async ({
  app,
  page,
  targetKind,
}) => {
  test.skip(targetKind === 'node', 'a real node has no domain fixtures');
  await app.resize({ width: WIDTH, height: 844 });
  await app.tabs.open('domains');
  const domains = new DomainsSection(page);
  await expect(domains.cardRecheckButton, 'no site card: the section is not mounted').toBeVisible({ timeout: 10000 });

  const scroll = await page.evaluate(() => document.scrollingElement?.scrollWidth ?? 0);
  expect.soft(scroll, 'the page is wider than the window').toBeLessThanOrEqual(WIDTH);
  const removes = await domains.cardRemoveButtons.all();
  expect.soft(removes.length, 'cards with a "Remove" button').toBeGreaterThan(0);
  for (const remove of removes) {
    const right = await domains.rightEdge(remove);
    expect.soft(right, `a "Remove" button goes beyond the window: right edge ${right}`).toBeLessThanOrEqual(WIDTH);
  }
});

test.describe('touch screen', () => {
  test.use({ hasTouch: true, isMobile: true });

  test('97-touch-targets: 390×844 touch: fields use 16px text, touch targets are at least 44×44, no horizontal scroll', async ({
    app,
    page,
  }) => {
    const MIN = 44;
    const sizes = (selector: string) =>
      page.evaluate((sel) => {
        const rect = (e: Element) => {
          const r = e.getBoundingClientRect();
          return { w: Math.round(r.width * 10) / 10, h: Math.round(r.height * 10) / 10, shown: r.width > 0 && r.height > 0 };
        };
        return Array.from(document.querySelectorAll(sel))
          .map(rect)
          .filter((r) => r.shown);
      }, selector);
    const expectBig = async (what: string, selector: string) => {
      const found = await sizes(selector);
      expect.soft(found.length, `${what}: no visible element`).toBeGreaterThan(0);
      for (const r of found) {
        expect.soft(r.w, `${what} is narrower than ${MIN}: ${r.w}×${r.h}`).toBeGreaterThanOrEqual(MIN);
        expect.soft(r.h, `${what} is lower than ${MIN}: ${r.w}×${r.h}`).toBeGreaterThanOrEqual(MIN);
      }
    };
    const noScroll = async (where: string) => {
      const scroll = await page.evaluate(() => document.scrollingElement?.scrollWidth ?? 0);
      expect.soft(scroll, `${where}: the page is wider than the window`).toBeLessThanOrEqual(WIDTH);
    };

    await app.resize({ width: WIDTH, height: 844 });
    expect(await page.evaluate(() => matchMedia('(pointer:coarse)').matches), 'touch emulation is off').toBe(true);

    await test.step('Towns: member menu button and link-buttons', async () => {
      await app.tabs.open('peers');
      await expectBig('member menu button', '.member-menu-btn');
      await expectBig('link-button', 'a.quiet, .peer-note:is(a), .link-more, .linkbtn');
      await noScroll('Towns');
    });

    await test.step('Settings: fields, summary, toggle touch area, link-buttons', async () => {
      await app.tabs.open('settings');
      const fonts = await page.evaluate(() =>
        Array.from(document.querySelectorAll('.input, textarea, select'))
          .filter((e) => e.getBoundingClientRect().width > 0)
          .map((e) => getComputedStyle(e).fontSize),
      );
      expect.soft(fonts.length, 'no visible field').toBeGreaterThan(0);
      for (const f of fonts) expect.soft(f, 'field font size').toBe('16px');
      await expectBig('summary', 'summary');
      await expectBig('toggle touch area', '.toggle input');
      await expectBig('link-button', 'a.quiet, .link-more, .linkbtn');
      await noScroll('Settings');
    });
  });
});

test('98-towns-head: 390×844: on "Towns" with one town the first member row starts within 280 px of the page top', async ({ app, page, targetKind }) => {
  test.skip(targetKind === 'node', 'a real node may have several towns');
  await app.resize({ width: WIDTH, height: 844 });
  await app.tabs.open('peers');
  const first = new MembersSection(page).list.getByRole('listitem').first();
  await expect(first, 'no member row').toBeVisible({ timeout: 10000 });
  const top = await first.evaluate((el) => el.getBoundingClientRect().top + window.scrollY);
  expect.soft(top, `the first member row starts too low: ${top} px`).toBeLessThanOrEqual(280);
});
