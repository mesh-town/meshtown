/* Diagnostics: the "browser connected" row comes from the shared check of the Home card. */

import { afterEach, describe, it } from "vitest";
import assert from "node:assert/strict";
import { diagnosticRows } from "./diag-checks.ts";
import { browserProbe, resetBrowserProbe } from "../home/browser/use-browser-probe.ts";
import { createStore } from "../core/store.ts";

afterEach(() => resetBrowserProbe());

const browserRow = () => diagnosticRows(createStore()).find((r) => r.key === "browser");

describe("diagnosticRows > browser", () => {
  it("browser row says connected with a check mark", () => {
    browserProbe.state = "connected";
    const r = browserRow();
    assert.equal(r.level, "ok");
    assert.equal(r.text, "This browser is connected to Mesh Town");
  });

  it("browser row says not connected and points to Home Setup", () => {
    browserProbe.state = "not-connected";
    const r = browserRow();
    assert.equal(r.level, "warn");
    assert.equal(r.text, 'This browser is not connected to Mesh Town. Open "Home" → "Setup".');
  });

  it("no browser row while the probe is unknown", () => {
    browserProbe.state = "unknown";
    assert.equal(browserRow(), undefined);
  });
});
