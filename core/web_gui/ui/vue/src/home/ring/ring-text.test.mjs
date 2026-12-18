/* The ring tooltip `ringTooltip(members)`: who is the exit and who is in the town, by name. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { ringTooltip } from "./ring-text.ts";

const member = (role, label, extra = {}) => ({ role, label, idFull: label + "_full", relayed: false, ...extra });
const names = (role, n) => Array.from({ length: n }, (_, i) => member(role, "m" + i));

describe("ringTooltip", () => {
  it("tooltip names the exit and online members", () => {
    const members = [member("via", "nas"), member("client", "kim"), member("online", "ann"), member("online", "bob"), member("offline", "old")];
    assert.equal(ringTooltip(members), "Exit: nas\nUses this computer as exit: kim\nOnline: ann, bob\nOffline: old");
  });

  it("tooltip says Exit: not chosen", () => {
    assert.equal(ringTooltip([member("online", "ann")]), "Exit: not chosen\nOnline: ann");
  });

  it("tooltip caps names at 5 and adds and N more", () => {
    assert.equal(ringTooltip(names("online", 7)), "Exit: not chosen\nOnline: m0, m1, m2, m3, m4 and 2 more");
  });

  it("tooltip marks a relayed exit as slower route", () => {
    assert.equal(ringTooltip([member("via", "nas", { relayed: true })]), "Exit: nas (slower route)");
    assert.equal(ringTooltip([member("via", "nas", { busy: true })]), "Exit: nas (overloaded)");
  });

  it("tooltip without members says No other members yet", () => {
    assert.equal(ringTooltip([]), "No other members yet");
  });
});
