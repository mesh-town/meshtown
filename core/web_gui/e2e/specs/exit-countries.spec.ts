import { test, expect } from '../fixtures/index';
import { patchMainState } from '../helpers/overview-route';
import { POLL_TIMEOUT_MS, type ConfigDoc, type Peer } from '../helpers/route-exits-api';
import { AppShell } from '../pages/app-shell';

test('exit-countries: a chosen country stays after a reload, and "Directly" clears it', async ({ page, target, api, consoleLog }) => {
  void consoleLog;
  // The demo node has one member with a country. Two members in one country give the "Any" tile.
  await patchMainState(page, (body: { peers?: Peer[] }) => ({
    ...body,
    peers: (body.peers || []).map((p) => (p.self ? p : { ...p, country: 'SE' })),
  }));
  const chosenCountry = async (): Promise<string | null | undefined> => {
    const { body } = await api.getJson<ConfigDoc & { config?: { route?: { country?: string | null } } }>('/api/config');
    return body?.config?.route?.country;
  };
  const app = new AppShell(page);
  await app.open(target.origin, target.token);
  const any = page.locator('#exit-list input[data-country="SE"]');
  const tile = page.locator('#exit-list .exit-tile').filter({ has: page.locator('input[data-country="SE"]') });

  await test.step('choose "Any in Sweden": the node gets the country', async () => {
    await tile.click();
    await expect.poll(chosenCountry, { timeout: POLL_TIMEOUT_MS }).toBe('SE');
  });

  await test.step('reload: the mark stays on the country', async () => {
    await page.reload();
    await expect(any).toBeChecked({ timeout: POLL_TIMEOUT_MS });
  });

  await test.step('"Directly" clears the country', async () => {
    await app.exitCard.chooseDirect();
    await expect.poll(chosenCountry, { timeout: POLL_TIMEOUT_MS }).toBeNull();
    await expect(app.exitCard.direct).toBeChecked();
  });
});
