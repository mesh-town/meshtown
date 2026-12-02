/* Texts of the networks block: fixed wording. The test pins the wording: changing a text
 * here is deliberate, together with the snapshots. */

import { describe, expect, it } from "vitest";
import * as texts from "./nets-texts.ts";

describe("nets-texts", () => {
  describe("the \"Which local networks can connect\" block", () => {
    it.each([
      ["NETS_TITLE", "Which local networks can connect"],
      ["NETS_SUB", "This applies to both the proxy and the settings page."],
      ["NETS_TAG", "after restart"],
      ["AUTO_NOTE", "Mesh Town now chooses the networks automatically."],
      ["AUTO_BTN", "Return to automatic choice"],
      ["EMPTY_HINT", "Choose at least one network."],
      ["SAVED_NOTE", "Saved. The change takes effect after Mesh Town restarts."],
      ["ROUTER_RESTART_NOTE", "The page is not available for a few seconds. Then it opens again automatically."],
    ])("%s", (name, expected) => {
      expect(texts[name]).toBe(expected);
    });
  });

  describe("warnings", () => {
    it("WARN_PROVIDER — the price of the \"Internet provider network\" checkbox", () => {
      expect(texts.WARN_PROVIDER).toBe(
        "If you choose this network, any device on the network that this router is connected to can use the proxy without a password and open this page. Examples are the network of your main home router and the network of your internet provider. Choose it only if that network is also yours.",
      );
    });

    it("HERE_NOTE — why the checkbox cannot be cleared for the network the page is opened from", () => {
      expect(texts.HERE_NOTE).toBe("You opened this page through this network, so you can't turn off access for it here. To do that, open the page from another network or from this computer.");
    });
  });

  describe("setup step 2 (router-only mode)", () => {
    it("PAC_INTRO_ROUTER — about a phone or computer connected to the router", () => {
      expect(texts.PAC_INTRO_ROUTER).toBe(
        "Enter this address once in the proxy settings of a phone or computer connected to the router. After that, the browser opens sites through Mesh Town automatically whenever you choose an exit. You don't need a password.",
      );
    });

    it("LAN_HINT_MULTI — which address to take when several networks are open", () => {
      expect(texts.LAN_HINT_MULTI).toBe("Choose the address from the same network as the device.");
    });

    it("ROUTER_ONLY_TEXT — the router's proxy is visible only to the router itself", () => {
      expect(texts.ROUTER_ONLY_TEXT).toBe("Only the router itself can use the proxy. Phones and computers at home can't use it.");
    });
  });

  describe("the \"Devices that can use the browser proxy\" description", () => {
    it("DESC_SOCKS_ACCESS_NETS — any device from the networks selected below", () => {
      expect(texts.DESC_SOCKS_ACCESS_NETS).toBe(
        "In local network mode, the proxy has no password. Any device on the networks you choose below can use it. The change takes effect after Mesh Town restarts.",
      );
    });
  });

  describe("words for a newcomer", () => {
    it("the texts have no localhost, WAN, LAN, \"interface\"", () => {
      const all = Object.values(texts).filter((v) => typeof v === "string").join("\n");
      expect(all).not.toMatch(/localhost|\bWAN\b|\bLAN\b|interface/i);
    });
  });
});
