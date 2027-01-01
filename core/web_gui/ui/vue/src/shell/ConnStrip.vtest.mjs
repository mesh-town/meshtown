/* The connection strip: the text and "Reload". Reload is an event upward. */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ConnStrip from "./ConnStrip.vue";

const BAD_TOKEN = { kind: "bad_token", text: "You opened this page from an old or incomplete link. Open it again: click the Mesh Town icon near the clock and choose \"Open Mesh Town…\"." };

describe("ConnStrip", () => {
  describe("no strip", () => {
    it("hidden and empty", () => {
      const w = mountStrip(null);
      expect(w.get("#conn-strip").attributes("hidden")).toBeDefined();
      expect(w.text()).toBe("");
    });
  });

  describe("live role", () => {
    it("the strip is announced by a screen reader: role=alert", () => {
      expect(mountStrip(null).get("#conn-strip").attributes("role")).toBe("alert");
    });
  });

  describe("regular strip", () => {
    it("shows the text, without a field and buttons", () => {
      const w = mountStrip({ kind: "disconnected", text: "Mesh Town is not responding" });
      expect(w.get("#conn-strip").attributes("hidden")).toBeUndefined();
      expect(w.text()).toBe("Mesh Town is not responding");
      expect(w.find("input").exists()).toBe(false);
      expect(w.find("button").exists()).toBe(false);
    });
  });

  describe("a token is needed", () => {
    it("the text only, no field and no button", () => {
      const w = mountStrip(BAD_TOKEN);
      expect(w.text()).toBe(BAD_TOKEN.text);
      expect(w.find("input").exists()).toBe(false);
      expect(w.find("button").exists()).toBe(false);
    });
  });

  describe("there is a session", () => {
    it("the \"token needed\" strip is not shown: empty and hidden", () => {
      const w = mount(ConnStrip, { props: { strip: BAD_TOKEN, hasSession: true } });
      expect(w.get("#conn-strip").attributes("hidden")).toBeDefined();
    });

    it("other strips stay during a session", () => {
      const w = mount(ConnStrip, { props: { strip: { kind: "disconnected", text: "Mesh Town is not responding" }, hasSession: true } });
      expect(w.get("#conn-strip").attributes("hidden")).toBeUndefined();
      expect(w.text()).toBe("Mesh Town is not responding");
    });
  });

  describe("settings changed in another tab", () => {
    it("\"Reload\" sends reload", async () => {
      const w = mountStrip({ kind: "changed", text: "Settings were changed in another browser tab or by Mesh Town itself Reload" });
      expect(w.text()).toContain("Settings were changed in another browser tab or by Mesh Town itself Reload");
      await w.get("#conn-strip-reload").trigger("click");
      expect(w.emitted("reload")).toHaveLength(1);
    });
  });
});

function mountStrip(strip) {
  return mount(ConnStrip, { props: { strip } });
}
