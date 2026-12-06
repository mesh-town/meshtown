import { test, expect } from '../fixtures/index';

test.describe('shared ports in the app', () => {
  test.use({ userAgent: 'Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android' });

  test('app-ports-readonly: the Shared ports section opens and shows "Ports shared with you"', async ({ page, app, target }) => {
    await app.open(target.origin, target.token);
    await page.goto(`${target.origin}/#peers/main/services`);
    await expect(page.getByText('Ports shared with you').first()).toBeVisible();
    await expect(page.locator('#ports-own-tbody')).toHaveCount(0);
  });
});
