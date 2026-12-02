import { test, expect } from '../fixtures/index';

const DOM_TIMEOUT_MS = 8000;

test.describe('136-home-browser-probe', () => {
  test('136-home-browser-probe: no browser request reaches the proxy — "This browser: not connected" and the "Connect this browser" button, the setup stays visible', async ({ app, targetKind }) => {
    test.skip(targetKind === 'node', 'the demo answers the probe by a flag; a real node needs a real browser through the proxy');
    const card = app.proxyCard;
    await expect.soft(card.probeStatus).toContainText('This browser: not connected', { timeout: DOM_TIMEOUT_MS });
    await expect.soft(card.probeConnect).toBeVisible();
    await expect.soft(card.tiles).toBeVisible();
    await card.pickScope('system');
    await expect.soft(card.pacRow).toBeVisible();
  });

  test.describe('connected', () => {
    test.use({ targetFlags: { extraArgs: ['--browser-connected'] } });

    test('136-home-browser-probe-connected: "This browser: connected" folds the card, "Show setup" expands it, "Hide setup" folds it again', async ({ app, targetKind }) => {
      test.skip(targetKind === 'node', 'the demo answers the probe by a flag; a real node needs a real browser through the proxy');
      const card = app.proxyCard;
      await expect.soft(card.probeStatus).toContainText('This browser: connected', { timeout: DOM_TIMEOUT_MS });
      await expect.soft(card.pacRow).toBeHidden();
      await expect.soft(card.probeConnect).toBeHidden();

      await card.probeSetupToggle.click();
      await expect.soft(card.tiles).toBeVisible();
      await card.pickScope('system');
      await expect.soft(card.pacRow).toBeVisible();
      await expect.soft(card.probeSetupToggle).toHaveText('Hide setup');

      await card.probeSetupToggle.click();
      await expect.soft(card.pacRow).toBeHidden();
      await expect.soft(card.tiles).toBeHidden();
    });
  });
});
