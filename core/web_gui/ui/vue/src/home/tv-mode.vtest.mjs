/* TV mode of the page (user agent with `MeshTownTV`): no scan button, the wizard names the left panel,
 * an arrow on an exit tile moves the focus and does not pick the exit. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { defineComponent, h } from "vue";
import { api } from "../core/api.ts";
import { createStore, STORE_KEY } from "../core/store.ts";
import { baseState, mountSection, PEER_FULL } from "../testing/section.mjs";
import { APP_UA, click, mountWizard, unmountWizard } from "../testing/wizard.mjs";
import ExitCard from "./exit/ExitCard.vue";
import InviteForm from "./join/InviteForm.vue";
import { useInviteJoin } from "./join/use-invite-join.ts";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const TV_UA = APP_UA + " MeshTownTV";
const IDS = { input: "x-input", button: "x-btn", error: "x-error", preview: "x-preview", note: "x-note", dup: "x-dup", open: "x-open", status: "x-status", title: "x-title" };
let wrapper;

beforeEach(() => {
  api.mockReset();
  api.mockResolvedValue(null);
  localStorage.clear();
});
afterEach(() => {
  wrapper?.unmount();
  wrapper = null;
  Reflect.deleteProperty(navigator, "userAgent");
});

const setUa = (ua) => Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });

describe("TV mode", () => {
  it("the invite form has no scan button on a TV and has one in the phone app", () => {
    for (const [ua, scan] of [[TV_UA, false], [APP_UA, true]]) {
      setUa(ua);
      const store = createStore();
      const Host = defineComponent({ setup: () => () => h(InviteForm, { join: useInviteJoin(store, { kind: "add" }), ids: IDS, title: "T" }) });
      wrapper = mount(Host, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
      expect(wrapper.find("a.invite-scan").exists()).toBe(scan);
      wrapper.unmount();
    }
  });

  it("the wizard says to press Connect on the left panel", async () => {
    const mounted = mountWizard({ ua: TV_UA, label: "family" });
    await click(mounted.wrapper, "#wizard-next");
    expect(mounted.wrapper.get("#wizard-connect-step").text()).toBe("Press Connect on the left panel");
    unmountWizard(mounted);
  });

  it("tiles take the focus and the radios do not, on a TV only", async () => {
    for (const [ua, tv] of [[TV_UA, true], [APP_UA, false]]) {
      setUa(ua);
      const mounted = mountSection(ExitCard, { state: baseState() });
      await flushPromises();
      const tiles = mounted.wrapper.findAll("label.exit-tile");
      expect(tiles.length).toBeGreaterThan(1);
      for (const tile of tiles) {
        expect(tile.attributes("tabindex")).toBe(tv ? "0" : undefined);
        expect(tile.get("input").attributes("tabindex")).toBe(tv ? "-1" : undefined);
      }
      mounted.wrapper.unmount();
    }
  });

  it("Enter on a tile picks its exit and an arrow does not", async () => {
    setUa(TV_UA);
    const mounted = mountSection(ExitCard, { state: baseState() });
    wrapper = mounted.wrapper;
    await flushPromises();
    const radio = wrapper.get(`input.exit-choice[data-id="${PEER_FULL}"]`);
    const direct = wrapper.get("#exit-direct");
    const press = (tile, key) => {
      const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
      tile.dispatchEvent(event);
      return event;
    };
    const directTile = direct.element.closest("label");
    const radioTile = radio.element.closest("label");
    api.mockClear();
    for (const key of ["ArrowDown", "ArrowRight", "ArrowUp", "ArrowLeft"]) expect(press(directTile, key).defaultPrevented, key).toBe(true);
    await flushPromises();
    expect(direct.element.checked).toBe(true);
    expect(api).not.toHaveBeenCalled();
    press(radioTile, "Enter");
    await flushPromises();
    expect(api).toHaveBeenCalled();
  });
});
