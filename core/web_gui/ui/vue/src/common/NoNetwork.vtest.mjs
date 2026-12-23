/* The "no town yet" note: the text and the link to Home. */

import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import NoNetwork from "./NoNetwork.vue";

describe("NoNetwork", () => {
  it("says to join with an invite or create a town, and links to Home", () => {
    const w = mount(NoNetwork);
    expect(w.text()).toBe("You haven't joined a town yet. On the \"Home\" tab, join a town with an invite or create a new town.");
    expect(w.get("a").attributes("href")).toBe("#home");
  });
});
