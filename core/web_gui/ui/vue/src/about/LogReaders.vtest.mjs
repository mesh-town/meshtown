/* The switch "Let members read this log": what it writes for each town, and what it shows after a refusal. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { STORE_KEY } from "../core/store.ts";
import { netsStore } from "../testing/nets-store.mjs";
import { PEER2_FULL, PEER_FULL } from "../testing/section.mjs";
import DebugCard from "./DebugCard.vue";

const SLOT = "abcdef";
const GONE = "D".repeat(64);
const HINT = "They get the log file while this device is online. It shows the sites you opened.";
const PHRASE = "The file has the log of all your towns and the state of your main town.";
const NOBODY = "Nobody can read the log yet. Choose a member.";
const ANDROID = "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android";
let wrapper;
let puts;
let reply;

const spec = (id, label) => ({ id, label, offers: [PEER_FULL, PEER2_FULL], exits: [] });
const answer = (status, data) => ({ ok: status === 200, status, text: async () => JSON.stringify(data) });
const refusal = () => answer(500, { error: { code: "io", message: "disk full" } });

// The node takes each PUT: it answers with the sent document.
function accept(body) {
  return answer(200, { rev: body.rev + 1, config: body.config });
}

async function mountCard({ readers, towns = [spec("main", "Home")], prepare, ua = ANDROID } = {}) {
  Object.defineProperty(navigator, "userAgent", { value: ua, configurable: true });
  puts = [];
  reply = accept;
  vi.stubGlobal("fetch", vi.fn((url, init) => {
    if (init?.method !== "PUT") return Promise.resolve(answer(200, {}));
    const body = JSON.parse(init.body);
    puts.push({ url: String(url), readers: body.config.log.readers });
    return Promise.resolve(reply(body));
  }));
  const store = netsStore(towns);
  if (readers !== undefined) store.config.log = { readers };
  prepare?.(store);
  wrapper = mount(DebugCard, { attachTo: document.body, global: { provide: { [STORE_KEY]: store } } });
  await flushPromises();
  return store;
}

const toggle = (slot = "main") => wrapper.get("#about-log-readers-" + slot);
const block = (slot = "main") => wrapper.get("#about-log-" + slot);
const member = (id, slot = "main") => block(slot).get(`[data-port-audience-node="${id}"]`);
const radio = (value, slot = "main") => wrapper.get(`#about-log-${slot}-audience-${value}`);

async function change(field, checked) {
  await field.setValue(checked);
  await flushPromises();
}

afterEach(() => {
  wrapper.unmount();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "userAgent");
});

describe("LogReaders", () => {
  it("no key: off and no choice; switching on writes [] and ticks nobody", async () => {
    await mountCard();
    expect(toggle().element.checked).toBe(false);
    expect(block().find(".port-audience").exists()).toBe(false);
    await change(toggle(), true);
    expect(puts).toEqual([{ url: "/api/config", readers: [] }]);
    expect(toggle().element.checked).toBe(true);
    expect(radio("nodes").element.checked).toBe(true);
    expect(block().findAll("input[type=checkbox][data-port-audience-node]").map((c) => c.element.checked)).toEqual([false, false]);
    expect(block().get(".log-readers-nobody").text()).toBe(NOBODY);
  });

  it("writes each choice at once; All members and back keeps the marks; off writes null", async () => {
    await mountCard({ readers: [] });
    await change(member(PEER_FULL), true);
    expect(block().find(".log-readers-nobody").exists()).toBe(false);
    await change(member(PEER_FULL), false);
    expect(block().get(".log-readers-nobody").text()).toBe(NOBODY);
    await change(member(PEER2_FULL), true);
    await change(radio("all"), true);
    expect(block().find(".log-readers-nobody").exists()).toBe(false);
    await change(radio("nodes"), true);
    expect(member(PEER2_FULL).element.checked).toBe(true);
    await change(toggle(), false);
    expect(puts.map((p) => p.readers)).toEqual([[PEER_FULL], [], [PEER2_FULL], "all", [PEER2_FULL], null]);
    expect(block().find(".port-audience").exists()).toBe(false);
  });

  it("All members from the settings, back to Selected members: []", async () => {
    await mountCard({ readers: "all" });
    await change(radio("nodes"), true);
    expect(puts.map((p) => p.readers)).toEqual([[]]);
  });

  it("after off and on, the old marks are gone", async () => {
    await mountCard({ readers: [PEER_FULL] });
    await change(toggle(), false);
    await change(toggle(), true);
    expect(puts.map((p) => p.readers)).toEqual([null, []]);
    expect(member(PEER_FULL).element.checked).toBe(false);
  });

  it.each([
    ["at once", () => Promise.reject(new Error("offline"))],
    ["late", () => new Promise((done) => setTimeout(() => done(refusal()), 10))],
  ])("a refusal %s: the error, and every field goes back", async (_, refuse) => {
    await mountCard({ readers: [PEER_FULL] });
    reply = refuse;
    const settle = async () => {
      await new Promise((done) => setTimeout(done, 30));
      await flushPromises();
    };
    await member(PEER2_FULL).setValue(true);
    await settle();
    expect(block().get('[role="alert"]').text()).toMatch(/^Couldn't save/);
    expect(member(PEER2_FULL).element.checked).toBe(false);
    expect(member(PEER_FULL).element.checked).toBe(true);
    await radio("all").setValue(true);
    await settle();
    expect(radio("nodes").element.checked).toBe(true);
    expect(radio("all").element.checked).toBe(false);
    await toggle().setValue(false);
    await settle();
    expect(toggle().element.checked).toBe(true);
    expect(member(PEER_FULL).element.checked).toBe(true);
    expect(puts).toHaveLength(3);
  });

  it("a refused switch on: the switch goes back to off", async () => {
    await mountCard();
    reply = () => Promise.reject(new Error("offline"));
    await change(toggle(), true);
    expect(toggle().element.checked).toBe(false);
    expect(block().find(".port-audience").exists()).toBe(false);
  });

  it("while a save runs, the fields are off and no second request goes out", async () => {
    await mountCard({ readers: [] });
    let finish;
    reply = (body) => new Promise((done) => (finish = () => done(accept(body))));
    await member(PEER_FULL).setValue(true);
    await flushPromises();
    expect(toggle().element.disabled).toBe(true);
    expect(block().get("fieldset.log-readers-fields").element.disabled).toBe(true);
    await change(toggle(), false);
    expect(puts).toHaveLength(1);
    finish();
    await flushPromises();
    expect(toggle().element.disabled).toBe(false);
    expect(block().get("fieldset.log-readers-fields").element.disabled).toBe(false);
    expect(member(PEER_FULL).element.checked).toBe(true);
  });

  // The browser drops the focus of a field that goes off; the test page does not, so the test drops it.
  async function saveWithLostFocus(field, checked) {
    let finish;
    reply = (body) => new Promise((done) => (finish = () => done(accept(body))));
    field.element.focus();
    await field.setValue(checked);
    await flushPromises();
    document.activeElement.blur();
    return async () => {
      finish();
      await flushPromises();
    };
  }

  it("after a save the focus is back on the field", async () => {
    await mountCard({ readers: [] });
    const finish = await saveWithLostFocus(member(PEER_FULL), true);
    expect(document.activeElement).toBe(document.body);
    await finish();
    expect(document.activeElement).toBe(member(PEER_FULL).element);
  });

  it("the row of a member that left goes away: the focus goes to the switch", async () => {
    await mountCard({ readers: [GONE] });
    const finish = await saveWithLostFocus(member(GONE), false);
    await finish();
    expect(document.activeElement).toBe(toggle().element);
  });

  it("the user went to another field during the save: the focus stays there", async () => {
    await mountCard({ readers: [] });
    const finish = await saveWithLostFocus(member(PEER_FULL), true);
    wrapper.get("#about-share-log").element.focus();
    await finish();
    expect(document.activeElement).toBe(wrapper.get("#about-share-log").element);
  });

  it.each([["a TV", ANDROID + " MeshTownTV", true], ["a phone", ANDROID, false]])("%s: an arrow on the choice moves only the focus on a TV", async (_, ua, taken) => {
    await mountCard({ readers: [], ua });
    const press = new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true });
    radio("nodes").element.dispatchEvent(press);
    expect(press.defaultPrevented).toBe(taken);
    expect(puts).toEqual([]);
  });

  it("a member that left is shown and can be removed", async () => {
    await mountCard({ readers: [GONE] });
    expect(member(GONE).element.checked).toBe(true);
    await change(member(GONE), false);
    expect(puts.map((p) => p.readers)).toEqual([[]]);
    expect(block().find(`[data-port-audience-node="${GONE}"]`).exists()).toBe(false);
  });

  it("settings changed elsewhere: the fields follow", async () => {
    const store = await mountCard();
    store.config = { ...store.config, log: { readers: [PEER2_FULL] } };
    await flushPromises();
    expect(toggle().element.checked).toBe(true);
    expect(member(PEER2_FULL).element.checked).toBe(true);
  });

  it("settings not loaded: the switch cannot be pressed", async () => {
    await mountCard({ prepare: (store) => (store.config = null) });
    expect(toggle().element.disabled).toBe(true);
  });

  it("two towns: two named switches, the write goes to its town, the hint speaks of all towns", async () => {
    await mountCard({ towns: [spec("main", "Home"), spec(SLOT, "Work")] });
    expect(wrapper.findAll("h3").map((h) => h.text())).toEqual(["Home", "Work"]);
    expect(block(SLOT).get(".hint").text()).toBe(`${HINT} ${PHRASE}`);
    await change(toggle(SLOT), true);
    await change(member(PEER_FULL, SLOT), true);
    expect(puts.map((p) => [p.url, p.readers])).toEqual([[`/api/net/${SLOT}/config`, []], [`/api/net/${SLOT}/config`, [PEER_FULL]]]);
    expect(toggle().element.checked).toBe(false);
  });

  it("one town: no town name, no phrase about all towns", async () => {
    await mountCard();
    expect(wrapper.find("h3").exists()).toBe(false);
    expect(block().get(".hint").text()).toBe(HINT);
  });
});
