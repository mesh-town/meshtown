/* Ring texts: the center and the legend — the exact words. */

import { describe, expect, it } from "vitest";
import { ringCenter, ringLegend } from "./ring-text.ts";

describe("ringCenter", () => {
  describe("no members", () => {
    it("green level — \"only you\"", () => {
      expect(ringCenter([], "green")).toEqual({ main: "only you", sub: "" });
    });

    it("red level — \"no network\"", () => {
      expect(ringCenter([], "red")).toEqual({ main: "no town", sub: "" });
    });

    it("grey level — \"no network\"", () => {
      expect(ringCenter([], "grey")).toEqual({ main: "no town", sub: "" });
    });
  });

  describe("members present", () => {
    it("\"N of M\": N not offline, M all members", () => {
      const m = members({ via: 1, client: 2, online: 3, offline: 4 });
      expect(ringCenter(m, "green")).toEqual({ main: "6 of 10", sub: "online" });
    });

    it("all offline — \"0 of 3\"", () => {
      expect(ringCenter(members({ offline: 3 }), "green")).toEqual({ main: "0 of 3", sub: "online" });
    });

    it("the level does not affect the text", () => {
      const m = members({ online: 2, offline: 1 });
      expect(ringCenter(m, "red")).toEqual(ringCenter(m, "green"));
      expect(ringCenter(m, "grey")).toEqual(ringCenter(m, "green"));
    });
  });
});

describe("ringLegend", () => {
  it("no members — empty", () => {
    expect(ringLegend([])).toEqual([]);
  });

  it("exit and client lines first, then one online line", () => {
    const m = members({ offline: 2, via: 1, online: 3 });
    expect(ringLegend(m).map((l) => l.role)).toEqual(["via", "online"]);
  });

  it("texts of all roles verbatim", () => {
    const m = [
      { role: "via", label: "Dad-PC", idFull: "v", relayed: false },
      ...members({ client: 5, online: 28, offline: 6 }),
    ];
    expect(ringLegend(m)).toEqual([
      { role: "via", text: "Your exit: Dad-PC", relayed: false },
      { role: "client", text: "Opening sites through you: 5", relayed: false },
      { role: "online", text: "34 of 40 members online", relayed: false },
    ]);
  });

  it("online line counts members that are not offline, over all members", () => {
    const m = members({ client: 5, online: 28, offline: 6 });
    expect(ringLegend(m).find((l) => l.role === "online").text).toBe("33 of 39 members online");
  });

  it("one member — singular", () => {
    expect(ringLegend(members({ online: 1 }))[0].text).toBe("1 of 1 member online");
  });

  it("several exits — a count line", () => {
    expect(ringLegend(members({ via: 2 }))[0].text).toBe("Exits: 2");
  });
});

/** Members by role: `members({ online: 3 })`. */
function members(counts) {
  return Object.entries(counts).flatMap(([role, n]) =>
    Array.from({ length: n }, (_, i) => ({ role, label: `${role}-${i}`, idFull: `${role}-${i}_full` })),
  );
}

describe("exit through another member", () => {
  const via = { role: "via", label: "nas", idFull: "n", relayed: true };

  it("the legend says it verbatim and marks the dot", () => {
    expect(ringLegend([via])).toEqual([
      { role: "via", text: "Your exit: nas — through another member", relayed: true },
      { role: "online", text: "1 of 1 member online", relayed: false },
    ]);
  });
});

describe("online members through another member", () => {
  const on = (label, relayed) => ({ role: "online", label, idFull: label, relayed });

  it("the legend does not split them off: one online line", () => {
    expect(ringLegend([on("a", false), on("b", true), on("c", true)])).toEqual([
      { role: "online", text: "3 of 3 members online", relayed: false },
    ]);
  });
});
