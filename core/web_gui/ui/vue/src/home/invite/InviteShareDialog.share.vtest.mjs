/* "Share invite…" in the window after "Create invite": the phone-app bridge first, then the Web Share API, else no button. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import InviteShareDialog from "./InviteShareDialog.vue";
import { inviteShareMessage } from "./invite-share-texts.ts";

const INVITE = "mesh-invite2-abcdefgh";
const MESSAGE = inviteShareMessage("https://mesh-town.github.io/#install", INVITE);
let wrapper;

afterEach(() => {
  wrapper.unmount();
  Reflect.deleteProperty(window, "webkit");
  Reflect.deleteProperty(navigator, "share");
});

async function opened() {
  wrapper = mount(InviteShareDialog, { props: { text: INVITE, qr: "", name: "Anna", warning: "" }, attachTo: document.body });
  wrapper.vm.open();
  await flushPromises();
  return wrapper;
}

const setBridge = (postMessage) => Object.defineProperty(window, "webkit", { value: { messageHandlers: { share: { postMessage } } }, configurable: true });
const setShare = (share) => Object.defineProperty(navigator, "share", { value: share, configurable: true });

describe("InviteShareDialog share button", () => {
  it("with the app bridge, the primary button posts the message to it", async () => {
    const post = vi.fn();
    const share = vi.fn();
    setBridge(post);
    setShare(share);
    const w = await opened();
    const button = w.get("#invite-share-send");
    expect(button.text()).toBe("Share invite…");
    expect(button.classes()).toContain("btn-primary");
    await button.trigger("click");
    expect(post).toHaveBeenCalledWith(MESSAGE);
    expect(share).not.toHaveBeenCalled();
  });

  it("without the bridge, navigator.share gets the message as text", async () => {
    const share = vi.fn(async () => {});
    setShare(share);
    const w = await opened();
    await w.get("#invite-share-send").trigger("click");
    expect(share).toHaveBeenCalledWith({ text: MESSAGE });
  });

  it("with neither, there is no share button", async () => {
    const w = await opened();
    expect(w.find("#invite-share-send").exists()).toBe(false);
  });

  it("a cancelled share shows no message", async () => {
    setShare(vi.fn(async () => { throw new DOMException("cancelled", "AbortError"); }));
    const w = await opened();
    await w.get("#invite-share-send").trigger("click");
    await flushPromises();
    expect(w.find("#invite-share-copy-status").exists()).toBe(false);
  });

  it("another error shows the message to copy by hand", async () => {
    setShare(vi.fn(async () => { throw new Error("broken"); }));
    const w = await opened();
    await w.get("#invite-share-send").trigger("click");
    await flushPromises();
    expect(w.get("#invite-share-copy-status").text()).toBe("Select and copy it by hand");
  });
});
