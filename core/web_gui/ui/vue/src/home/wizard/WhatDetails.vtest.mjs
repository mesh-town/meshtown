/* "Details" under the tiles of the one question: collapsed, follows the chosen tile, stays open across a change. */

import { afterEach, describe, expect, it } from "vitest";
import { baseConfig, baseState } from "../../testing/section.mjs";
import { WINDOWS_EDGE, click, mountWizard, unmountWizard } from "../../testing/wizard.mjs";
import { WHAT_DETAILS_MORE, WHICH_MODE_URL, whatDetailsText } from "./mode-texts.ts";

const LISTEN = "127.0.0.1:1091";
const STATE = () => baseState({ tunnel: { enabled: false, status: "off", iface: null, error: null }, socks: { enabled: true, listen: LISTEN } });
let mounted;
const mount = () => (mounted = mountWizard({ mark: "browser", scope: "system", ua: WINDOWS_EDGE, state: STATE(), config: baseConfig({ tunnel: { available: true } }) }));
// The hover hints of PAC and SOCKS5 sit inside the paragraph; the shown text is without them.
const text = (wrapper) => {
  const p = wrapper.get("#what-details-text").element.cloneNode(true);
  p.querySelectorAll(".term-tip").forEach((t) => t.remove());
  return p.textContent;
};

afterEach(() => unmountWizard(mounted));

describe("WhatDetails", () => {
  it("closed by default, the summary says \"Details\"", () => {
    const { wrapper } = mount();
    const details = wrapper.get("details#what-details");
    expect(details.attributes("open")).toBeUndefined();
    expect(details.get("summary").text()).toBe("Details");
  });

  it("the text follows the tile", async () => {
    const { wrapper } = mount();
    expect(text(wrapper)).toBe(whatDetailsText("proxy", LISTEN));
    expect(text(wrapper)).toContain(LISTEN);
    await click(wrapper, "#scope-browser");
    expect(text(wrapper)).toBe(whatDetailsText("browser", LISTEN));
    await click(wrapper, "#scope-tunnel");
    expect(text(wrapper)).toBe(whatDetailsText("tunnel", LISTEN));
  });

  it("an open line stays open after another tile is picked", async () => {
    const { wrapper } = mount();
    wrapper.get("details#what-details").element.open = true;
    await click(wrapper, "#scope-browser");
    expect(wrapper.get("details#what-details").element.open).toBe(true);
    expect(text(wrapper)).toBe(whatDetailsText("browser", LISTEN));
  });

  it("PAC in the text is a term with a hint", () => {
    const { wrapper } = mount();
    const term = wrapper.get("#what-details-text .term");
    expect(term.text()).toContain("PAC");
    expect(term.find(".term-tip").exists()).toBe(true);
  });

  it("the link to the mode page: address, new tab, noopener, text; stays after a tile change", async () => {
    const { wrapper } = mount();
    const check = () => {
      const a = wrapper.get("#what-details-more");
      expect(a.attributes("href")).toBe(WHICH_MODE_URL);
      expect(a.attributes("target")).toBe("_blank");
      expect(a.attributes("rel")).toContain("noopener");
      expect(a.text()).toBe(WHAT_DETAILS_MORE);
    };
    check();
    await click(wrapper, "#scope-browser");
    check();
  });
});
