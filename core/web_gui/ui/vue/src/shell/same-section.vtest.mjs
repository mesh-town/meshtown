/* A click on a link to the open section does nothing; all other clicks keep their usual action. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { api } from "../core/api.ts";
import { STORE_KEY, createStore } from "../core/store.ts";
import { baseConfig, baseState } from "../testing/section.mjs";
import { stubNarrow } from "../testing/narrow-media.mjs";
import AppShell from "./AppShell.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

let wrapper;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("fetch", async () => new Response("{}", { status: 404 }));
  sessionStorage.clear();
  location.hash = "#domains";
  api.mockImplementation(async (_method, path) => {
    if (path === "/api/state") return baseState({ config_rev: 1 });
    if (path === "/api/config") return { config: baseConfig(), rev: 1 };
    return null;
  });
});
afterEach(() => {
  wrapper.unmount();
  vi.useRealTimers();
  location.hash = "";
});

describe("a link to a section", () => {
  it("click on the open section does nothing", async () => {
    await mountShell(false);
    expect(passes("#tab-domains", {})).toBe(false);
  });

  it("click on another section works", async () => {
    await mountShell(false);
    expect(passes("#tab-settings", {})).toBe(true);
  });

  it("a click with a modifier key or another button keeps its action", async () => {
    await mountShell(false);
    for (const init of [{ ctrlKey: true }, { metaKey: true }, { shiftKey: true }, { button: 1 }]) {
      expect(passes("#tab-domains", init), JSON.stringify(init)).toBe(true);
    }
  });

  it("menu closes on the open section", async () => {
    location.hash = "#network";
    await mountShell(true);
    await wrapper.get(".tab-more-btn").trigger("click");
    expect(passes(".tab-menu #tab-network", {})).toBe(false);
    await flushPromises();
    expect(wrapper.find(".tab-menu").exists()).toBe(false);
  });
});

/** Sends a click to the element; `false` — the page stopped the action of the link. */
function passes(selector, init) {
  const event = new MouseEvent("click", { bubbles: true, cancelable: true, button: 0, ...init });
  return wrapper.get(selector).element.dispatchEvent(event);
}

async function mountShell(narrow) {
  stubNarrow(narrow);
  wrapper = mount(AppShell, { attachTo: document.body, global: { provide: { [STORE_KEY]: createStore() } } });
  await flushPromises();
  await vi.advanceTimersByTimeAsync(0);
  await flushPromises();
}
