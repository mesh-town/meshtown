/* The whole page with the setup wizard on its VPN answer: the Overview, the wizard and the Apps tab are in the document together,
 * so a field id that two components draw would appear twice. */

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { demoConfig, demoState } from "../testing/demo-node.mjs";
import { createFakeNode } from "../testing/fake-node.mjs";
import { mountPage, unmountPage } from "../testing/page.mjs";
import { WINDOWS_EDGE } from "../testing/wizard.mjs";

const IDS = [
  "app-editor", "app-name", "app-add", "app-browse", "app-file", "app-rows", "app-error", "app-list",
  "peers-invite-note", "home-invite-note", "invite-share-text-btn", "invite-share-qr-btn", "invite-share-text", "invite-value",
  "invite-share-copy", "invite-reach-warning", "invite-share-close",
];

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("meshtown.proxyScope", "tunnel");
  Object.defineProperty(navigator, "userAgent", { value: WINDOWS_EDGE, configurable: true });
});
afterEach(() => {
  unmountPage();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("the page with the VPN branch open", () => {
  it("no id of the app list or the invite is in the document more than once", async () => {
    const tunnel = { enabled: false, status: "off", iface: null, error: null };
    const config = demoConfig();
    config.tunnel = { ...(config.tunnel ?? {}), available: true, apps_mode: "selected", apps: ["a.exe"] };
    const node = createFakeNode({ state: demoState({ tunnel }), config });
    const { wrapper } = await mountPage(node);
    const counts = Object.fromEntries(IDS.map((id) => [id, wrapper.element.ownerDocument.querySelectorAll("[id='" + id + "']").length]));
    const twice = Object.entries(counts).filter(([, n]) => n > 1);
    expect(twice).toEqual([]);
  });
});
