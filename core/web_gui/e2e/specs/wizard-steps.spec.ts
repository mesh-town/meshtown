import { test, expect } from '../fixtures/index';
import { WIZARD_TEXT } from '../pages/home/wizard';

// The step-by-step setup of a node that is already in a network: the exit screen first, then the questions on one page.
// The proxy is on in the demo snapshot; on a real node it depends on startup flags.

test.describe('the setup wizard of a node in a network', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'the proxy is on in the demo node snapshot; on a real node it depends on startup flags');

  test('125-wizard-steps: exit first → Next → all apps → instruction opens under the answers → Finish: the progress counts 2, 3, 3 of 3, the instruction shows the address, Finish opens Overview and keeps the done mark', async ({ app, page }) => {
    const wizard = app.wizard;

    await test.step('given: a node in a network, the Setup tab is open — the exit screen comes first, step 2 of 3, Next not Finish', async () => {
      await wizard.open();
      await wizard.expectScreen('exit');
      await expect.soft(wizard.progress).toHaveText('Step 2 of 3');
      await expect.soft(wizard.nextButton).toBeVisible();
      await expect.soft(wizard.finishButton).toHaveCount(0);
    });

    await test.step('when Next is clicked, then the questions page opens at the instruction with one browser and Firefox pressed, step 3 of 3, and the browser mark is kept', async () => {
      await wizard.next();
      await wizard.expectCursor('guide');
      await expect.soft(wizard.rows).toHaveCount(4);
      await expect.soft(wizard.rowHeading('scope')).toHaveText(WIZARD_TEXT.whatQuestion);
      await expect.soft(wizard.tile('scope-browser')).toHaveAttribute('aria-pressed', 'true');
      await expect.soft(wizard.tile('browser-firefox')).toHaveAttribute('aria-pressed', 'true');
      await expect.soft(wizard.rowHeading('strict')).toHaveText(WIZARD_TEXT.strictQuestion);
      await expect.soft(wizard.tile('strict-off')).toHaveAttribute('aria-pressed', 'true');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up Firefox');
      await expect.soft(wizard.progress).toHaveText('Step 3 of 3');
      await expect.poll(() => wizard.setupMark()).toBe('browser');
    });

    await test.step('when "All apps" is chosen, then the system and instruction rows open under it, step 3 of 3, the last button is Finish', async () => {
      await wizard.tile('scope-system').click();
      await wizard.expectCursor('guide');
      await expect.soft(wizard.rows).toHaveCount(4);
      await expect.soft(wizard.rowHeading('os')).toHaveText(WIZARD_TEXT.osQuestion);
      await expect.soft(wizard.rows.filter({ has: page.locator('#browser-seg') })).toHaveCount(0);
      await expect.soft(wizard.progress).toHaveText('Step 3 of 3');
      await expect.soft(wizard.strip.locator('li')).toHaveCount(3);
      await expect.soft(wizard.region.locator('#wizard-check-browser')).toHaveAttribute('href', 'http://meshtown/');
      await expect.soft(wizard.finishButton).toBeVisible();
    });

    await test.step('when macOS is chosen in the row above, then the instruction stays open and shows the setup address', async () => {
      await wizard.tile('os-mac').click();
      await wizard.expectCursor('guide');
      await expect.soft(app.proxyCard.addressText).toHaveText(/^http:\/\/127\.0\.0\.1:\d+\/proxy\.pac$/);
    });

    await test.step('when Finish is clicked, then Overview opens and the done mark is kept', async () => {
      await wizard.finish();
      await expect.soft(wizard.overviewTab).toHaveAttribute('aria-selected', 'true');
      await expect.soft(wizard.region).toHaveCount(0);
      await expect.soft(app.proxyCard.card).toBeVisible();
      await expect.poll(() => wizard.setupMark()).toBe('done');
    });
  });

  test('126-wizard-term-hint: Tab from the hand setup button reaches the term "SOCKS5" and its hint shows; Escape hides it', async ({ app, page }) => {
    const wizard = app.wizard;

    await test.step('given: the instruction for all apps on macOS; the hint is hidden', async () => {
      await wizard.openQuestions();
      await wizard.toGuide('system', 'mac');
      await expect.soft(wizard.tooltip).toBeHidden();
    });

    await test.step('when Tab is pressed from the hand setup button, then the first term is focused and its hint is visible', async () => {
      await wizard.moreOptionsSummary.click();
      await app.proxyCard.manualToggle.click();
      await expect.soft(app.proxyCard.manualToggle).toHaveAttribute('aria-expanded', 'true');
      await app.proxyCard.manualToggle.focus();
      await page.keyboard.press('Tab');
      await expect.soft(wizard.terms.first()).toBeFocused();
      await expect.soft(wizard.terms.first()).toHaveText(/SOCKS5/);
      await expect.soft(wizard.tooltip).toBeVisible();
    });

    await test.step('when Escape is pressed, then the term loses the focus and the hint hides', async () => {
      await page.keyboard.press('Escape');
      await expect.soft(wizard.terms.first()).not.toBeFocused();
      await expect.soft(wizard.tooltip).toBeHidden();
    });
  });

  test('127-wizard-back: the strip returns from the questions to the exit screen and Next comes back with the earlier choices pressed; the questions page has no Back', async ({ app }) => {
    const wizard = app.wizard;

    await test.step('given: Windows is chosen (not the default of the system in use), the instruction is open; no Back on the page', async () => {
      await wizard.openQuestions();
      await expect.soft(wizard.backButton, 'the questions page in a network').toHaveCount(0);
      await wizard.toGuide('system', 'windows');
      await expect.soft(wizard.backButton).toHaveCount(0);
    });

    await test.step('when the Exit step of the strip and then Next are clicked, then the page is open down to the instruction with the choices pressed', async () => {
      await wizard.strip.locator('#wizard-strip-exit').click();
      await wizard.expectScreen('exit');
      await expect.poll(() => wizard.setupMark()).toBe('exit');
      await wizard.next();
      await wizard.expectCursor('guide');
      await expect.soft(wizard.tile('os-windows')).toHaveAttribute('aria-pressed', 'true');
      await expect.soft(wizard.tile('os-mac')).toHaveAttribute('aria-pressed', 'false');
      await expect.soft(wizard.tile('scope-system')).toHaveAttribute('aria-pressed', 'true');
    });
  });
});

// Safari exists only on macOS: the page detects the system from the user agent, so the cases below fix it.
const MAC_SAFARI = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15';

test.describe('the answers of the setup wizard', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'the proxy is on in the demo node snapshot; on a real node it depends on startup flags');
  test.use({ userAgent: MAC_SAFARI });

  test('131-wizard-answers: one browser → Safari → all apps gives the all-apps instruction; the system and the sub-tab change keep the answers shown', async ({ app, page }) => {
    const wizard = app.wizard;
    const pressed = (id: Parameters<typeof wizard.tile>[0]) => expect.soft(wizard.tile(id)).toHaveAttribute('aria-pressed', 'true');

    await test.step('given: one browser, Safari pressed — the instruction is for Safari', async () => {
      await wizard.openQuestions();
      await wizard.toGuide('browser', 'mac', 'safari');
      await pressed('browser-safari');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up Safari');
    });

    await test.step('when "Set up for all apps" is clicked, then the instruction is for all apps on macOS and the browser row is gone', async () => {
      await wizard.region.locator('#guide-to-system').click();
      await wizard.expectCursor('guide');
      await pressed('scope-system');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up all apps on macOS');
      await expect.soft(wizard.tile('browser-safari')).toHaveCount(0);
    });

    await test.step('when the system is Windows and then one browser again, then the browser row shows this computer\'s Safari', async () => {
      await wizard.tile('os-windows').click();
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up all apps on Windows');
      await wizard.tile('scope-browser').click();
      await pressed('browser-safari');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up Safari');
    });

    await test.step('when Firefox is chosen and the tab goes to Overview and back, then Firefox is still pressed under the same instruction', async () => {
      await wizard.tile('browser-firefox').click();
      await wizard.openOverview();
      await wizard.open();
      await wizard.expectCursor('guide');
      await pressed('browser-firefox');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up Firefox');
    });

    await test.step('when the page is reloaded, then the Setup tab opens on the instruction with Firefox pressed', async () => {
      await page.reload();
      await wizard.open();
      await wizard.expectCursor('guide');
      await pressed('browser-firefox');
      await expect.soft(wizard.rowHeading('guide')).toHaveText('Set up Firefox');
    });
  });
});

test.describe('layout of the wizard screens', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'the proxy is on in the demo node snapshot; on a real node it depends on startup flags');

  test('135-wizard-scroll-title: in a 1366x768 window Next from the exit screen leaves the card heading in the window', async ({ app, page }) => {
    const wizard = app.wizard;
    await page.setViewportSize({ width: 1366, height: 768 });
    await wizard.open();
    await wizard.expectScreen('exit');
    await wizard.next();
    await wizard.expectCursor('guide');
    await expect(wizard.title).toBeInViewport();
  });

  test('128-wizard-exit-spacing: on the exit screen the name hint is at least 8px above the "Let members" row', async ({ app, page }) => {
    const wizard = app.wizard;
    await wizard.openQuestions();
    await wizard.toGuide('system', 'mac');
    await wizard.strip.locator('#wizard-strip-exit').click();
    await wizard.expectScreen('exit');
    const hint = page.locator('#wizard-screen').getByText('Other members see this name');
    const row = page.locator('#wizard-screen .home-exit-toggle');
    await expect(row).toBeVisible();
    // Both boxes in one call: the wizard scrolls smoothly, two separate reads can see two scroll positions.
    const [hEl, rEl] = [await hint.elementHandle(), await row.elementHandle()];
    const gap = await page.evaluate(([a, b]) => b!.getBoundingClientRect().top - a!.getBoundingClientRect().bottom, [hEl, rEl]);
    expect(gap).toBeGreaterThanOrEqual(8);
  });

  test('130-wizard-strip-side: the strip of steps stands left of the page on a wide card and above it on a narrow one', async ({ app, page }) => {
    const wizard = app.wizard;
    await page.setViewportSize({ width: 1280, height: 900 });
    await wizard.openQuestions();
    await wizard.toGuide('system', 'mac');
    const [wide, wideRows] = [await wizard.strip.boundingBox(), await wizard.screen.boundingBox()];
    expect(wide!.x + wide!.width).toBeLessThanOrEqual(wideRows!.x);
    await page.setViewportSize({ width: 390, height: 900 });
    const [narrow, narrowRows] = [await wizard.strip.boundingBox(), await wizard.screen.boundingBox()];
    expect(narrow!.y + narrow!.height).toBeLessThanOrEqual(narrowRows!.y);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  });

  for (const width of [1280, 390]) {
    for (const term of ['first', 'last'] as const) {
      test(`129-wizard-term-tip-${width}-${term}: the hint of a term opens at the word and stays inside the window at ${width}px`, async ({ app, page }) => {
        const wizard = app.wizard;
        await page.setViewportSize({ width, height: 900 });
        await page.emulateMedia({ colorScheme: 'light' });
        await wizard.openQuestions();
        await wizard.toGuide('system', 'mac');
        await wizard.moreOptionsSummary.click();
        await app.proxyCard.manualToggle.click();
        const word = wizard.terms[term]();
        await word.focus();
        await expect(wizard.tooltip).toBeVisible();
        const [w, t] = [await word.boundingBox(), await wizard.tooltip.boundingBox()];
        expect(Math.abs(t!.x - w!.x)).toBeLessThanOrEqual(width === 1280 && 80 || 280);
        expect(t!.x + t!.width).toBeLessThanOrEqual(width);
        expect(t!.x).toBeGreaterThanOrEqual(0);
        expect(t!.y).toBeGreaterThanOrEqual(w!.y + w!.height - 2);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      });
    }
  }
});

test.describe('the choice groups of the wizard', () => {
  test.skip(({ targetKind }) => targetKind === 'node', 'the proxy is on in the demo node snapshot; on a real node it depends on startup flags');

  test('wizard_address_opens_step: the address names the step; a link to #home/exit opens the exit screen from the questions page', async ({ app, page }) => {
    const wizard = app.wizard;

    await test.step('given: the questions page is open — the address names its step', async () => {
      await wizard.openQuestions();
      await expect.soft(page).toHaveURL(/#home\/guide$/);
    });

    await test.step('when the address changes to #home/exit, then the exit screen opens', async () => {
      await page.evaluate(() => { location.hash = '#home/exit'; });
      await wizard.expectScreen('exit');
      await expect.soft(page).toHaveURL(/#home\/exit$/);
    });
  });

  test('picked_choice_is_highlighted: in a choice group the pressed button has the soft accent background and its neighbour does not', async ({ app, page }) => {
    await app.wizard.open();
    await app.wizard.next();
    await app.wizard.expectCursor('guide');
    // The system group and "When off" are the choice groups on this screen.
    const counts = await Promise.all(['#os-seg', '#strict-seg'].map(async (g) => [g, await page.locator(`${g} .btn`).count()] as const));
    expect(counts.some(([, n]) => n > 1), 'at least one choice group is on screen').toBe(true);
    for (const [group] of counts.filter(([, n]) => n > 1)) {
      const buttons = page.locator(`${group} .btn`);
      const fills = await buttons.evaluateAll((els) => {
        const probe = document.createElement('i');
        probe.style.background = 'var(--accent-soft)';
        document.body.append(probe);
        const soft = getComputedStyle(probe).backgroundColor;
        probe.remove();
        return { soft, list: els.map((e) => [e.getAttribute('aria-pressed'), getComputedStyle(e).backgroundColor]) };
      });
      for (const [pressed, bg] of fills.list) expect.soft(bg === fills.soft, group).toBe(pressed === 'true');
    }
  });
});
