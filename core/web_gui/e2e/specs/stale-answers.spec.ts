import { test, expect } from '../fixtures/index';
import { SharedPort } from '../helpers/shared-port';
import { AppShell } from '../pages/app-shell';
import { GLOSSARY } from '../pages/glossary';

const POLL_TIMEOUT_MS = 15000;

test('140-stale-answers: another program answers on the page port with a long cache time; when the node is back, the page shows the node', async ({
  page,
  target,
  // The listeners of the console fixture must be in place before the page opens.
  consoleLog,
}) => {
  void consoleLog;
  const port = new SharedPort(target);
  const origin = await port.listen();
  try {
    const app = new AppShell(page);
    await app.open(origin, target.token);
    port.foreignAnswers(true);
    await expect.poll(() => port.paths, { message: 'the other program', timeout: POLL_TIMEOUT_MS }).toContain('/api/overview');

    port.foreignAnswers(false);
    await expect.poll(() => port.paths, { message: 'the open page asks the node', timeout: POLL_TIMEOUT_MS }).toContain('/api/overview');
    // Without a valid answer the page does not become ready.
    await app.open(origin, target.token);
    await expect(app.topPanel.statusLine, 'after a new load of the page').not.toContainText(GLOSSARY.nodeNotResponding);
  } finally {
    await port.close();
  }
});
