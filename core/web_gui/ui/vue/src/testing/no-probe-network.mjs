/* Setup file of the `dom` project: component tests never reach the network.
 * `runProbe` (the browser check) answers "unknown" at once. Any other `fetch` that a test does not stub fails at once,
 * so happy-dom has no pending request to abort at teardown. `home/browser/browser-probe.test.mjs` runs in the `node` project
 * and tests the real `runProbe`; a test that needs its own `fetch` stubs it with `vi.stubGlobal`. */

import { beforeEach, vi } from "vitest";

vi.mock("../home/browser/browser-probe.ts", async (importOriginal) => ({
  ...(await importOriginal()),
  runProbe: vi.fn(async () => "unknown"),
}));

beforeEach(() => {
  vi.stubGlobal("fetch", () => Promise.reject(new TypeError("network is off in component tests")));
});
