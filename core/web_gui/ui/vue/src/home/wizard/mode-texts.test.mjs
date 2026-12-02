/* The "Details" texts under the chosen answer of the one question (`mode-texts.ts`). */

import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { NET_NAME } from "../../common/words.ts";
import { WHAT_DETAILS_LABEL, WHICH_MODE_URL, whatDetailsText } from "./mode-texts.ts";

const LISTEN = "127.0.0.1:1080";
const BROWSER = "Firefox gets the setup address (a PAC file) or the proxy 127.0.0.1:1080, SOCKS5. Nothing changes in the system. Other browsers use the system setting: choose \"In all apps\" for them.";
const PROXY = `The setup address is a PAC file that ${NET_NAME} provides. It tells apps to use the local proxy 127.0.0.1:1080 (SOCKS5 and HTTP). Only apps that use the system proxy follow it. Games, some messaging apps and command-line tools connect directly. Only TCP traffic goes through ${NET_NAME}.`;
const TUNNEL = `A system service adds a virtual network adapter. It sends the traffic of the chosen apps to ${NET_NAME}: all TCP ports, UDP and DNS. ${NET_NAME} finds the apps by program name (.exe on Windows, .app on macOS). Other apps connect directly. The virtual network does not start while another VPN is on: a computer can use only one VPN at a time.`;

describe("whatDetailsText", () => {
  it("the label is \"Details\"", () => {
    assert.equal(WHAT_DETAILS_LABEL, "Details");
  });

  it("the three answers, verbatim", () => {
    assert.equal(whatDetailsText("browser", LISTEN), BROWSER);
    assert.equal(whatDetailsText("proxy", LISTEN), PROXY);
    assert.equal(whatDetailsText("tunnel", LISTEN), TUNNEL);
  });

  it("the listen address goes into the browser and proxy texts", () => {
    assert.ok(whatDetailsText("browser", "127.0.0.1:1091").includes("127.0.0.1:1091"));
    assert.ok(whatDetailsText("proxy", "127.0.0.1:1091").includes("127.0.0.1:1091"));
  });

  it("no address: \"the local proxy\", no \"undefined\", no \"{port}\"", () => {
    for (const listen of [null, undefined]) {
      for (const what of ["browser", "proxy", "tunnel"]) {
        const text = whatDetailsText(what, listen);
        assert.ok(!text.includes("undefined") && !text.includes("{") && !text.includes("null"), text);
      }
      assert.ok(whatDetailsText("browser", listen).includes("or the local proxy, SOCKS5"));
      assert.ok(whatDetailsText("proxy", listen).includes("use the local proxy (SOCKS5"));
    }
  });

  it("the source spells the product name only through NET_NAME", () => {
    const source = fs.readFileSync(fileURLToPath(new URL("./mode-texts.ts", import.meta.url)), "utf8");
    const code = source.replace(/\/\*[\s\S]*?\*\//g, "").split("\n").filter((l) => !l.trim().startsWith("//")).join("\n");
    assert.ok(!code.includes(NET_NAME));
  });

  it("the page link ends with the USAGE anchor and the heading exists", () => {
    assert.ok(WHICH_MODE_URL.endsWith("/docs/USAGE.md#which-mode-to-choose"));
    const usage = fs.readFileSync(fileURLToPath(new URL("../../../../../../../docs/USAGE.md", import.meta.url)), "utf8");
    assert.ok(usage.split("\n").includes("## Which mode to choose"));
  });
});
