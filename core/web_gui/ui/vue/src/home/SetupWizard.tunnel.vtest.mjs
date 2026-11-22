/* The wizard offers the "mode" row only where the VPN can be turned on (`tunnel.available`). */

import { afterEach, describe, expect, it } from "vitest";
import { baseConfig, baseState } from "../testing/section.mjs";
import { click, mountWizard, rows, unmountWizard } from "../testing/wizard.mjs";

const TUNNEL = { enabled: false, status: "off", iface: null, error: null };
let mounted;
const mount = (available) => (mounted = mountWizard({
  mark: "browser", scope: "system", state: baseState({ tunnel: TUNNEL, socks: { enabled: true, listen: "127.0.0.1:1080" } }), config: baseConfig({ tunnel: { available } }),
}));

afterEach(() => unmountWizard(mounted));

describe("SetupWizard > mode row", () => {
  it("shown for Windows when the VPN is available", async () => {
    const { wrapper } = mount(true);
    await click(wrapper, "#os-windows");
    expect(rows(wrapper)).toContain("mode");
  });

  it("no mode row when the VPN is not available, even for Windows", async () => {
    const { wrapper } = mount(false);
    await click(wrapper, "#os-windows");
    expect(rows(wrapper)).not.toContain("mode");
  });
});
