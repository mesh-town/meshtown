import { test, expect } from '../fixtures/index';

test('96-about: #about opens the section with the version line and the site link', async ({ app, page }) => {
  await app.tabs.open('about');
  await app.tabs.expectShown('about');
  await expect.soft(page.locator('#about-version'), 'version line').toHaveText(/^Version \S+/);
  await expect.soft(page.locator('#about-site'), 'site link').toHaveAttribute('href', 'https://mesh-town.github.io/');
});
