/* `status-line.ts`: the header status line, "N online" and the identity strip. */

import { describe, it, vi } from "vitest";
import assert from "node:assert/strict";
import { NET_NAME } from "../common/words.ts";
import { createConn } from "./conn.ts";
import { identityStrip, othersOnlineText, statusLine } from "./status-line.ts";
import { membersReply } from "../testing/members-fixtures.mjs";

describe("statusLine", () => {
  describe("node not visible", () => {
    it("awaitingToken — \"You need a new link to this page\", takes priority over \"stopped\" and \"not responding\"", () => {
      const conn = createConn();
      conn.awaitingToken = true;
      const want = { level: "grey", text: "You need a new link to this page" };
      assert.deepEqual(statusLine(node("running"), conn), want);
      conn.stopped = true;
      assert.deepEqual(statusLine(node("running"), conn), want);
      assert.deepEqual(statusLine(null, conn), want);
    });

    it("state === null — grey \"Mesh Town is not responding\"", () => {
      assert.deepEqual(statusLine(null, createConn()), { level: "grey", text: "Mesh Town is not responding" });
    });

    it("disconnected strip with a live state — also \"Mesh Town is not responding\"", () => {
      const conn = createConn();
      conn.strip = { kind: "disconnected", text: "Mesh Town is not responding" };
      assert.deepEqual(statusLine(node("running"), conn), { level: "grey", text: "Mesh Town is not responding" });
    });

    it("stopped — grey \"<program name> is stopped\"", () => {
      const conn = createConn();
      conn.stopped = true;
      assert.deepEqual(statusLine(node("running"), conn), { level: "grey", text: NET_NAME + " is stopped" });
    });
  });

  describe("node changes state", () => {
    it("starting — \"Mesh Town is starting…\"", () => {
      assert.deepEqual(statusLine(node("starting"), createConn()), { level: "grey", text: NET_NAME + " is starting…" });
    });

    it("stopping — \"Mesh Town is stopping…\"", () => {
      assert.deepEqual(statusLine(node("stopping"), createConn()), { level: "grey", text: NET_NAME + " is stopping…" });
    });
  });

  describe("no network", () => {
    it("grey \"You haven't joined a town yet\"", () => {
      const got = statusLine(node("running", { network: null }), createConn());
      assert.deepEqual(got, { level: "grey", text: "You haven't joined a town yet" });
    });

    it("the node is looking for the network by invite — \"Looking for the town \"…\"…\", as on Home", () => {
      const invite = { state: "waiting", message: "", label: "home", expires_unix: 1 };
      const got = statusLine(node("running", { network: null, node: { status: "running", invite_join: invite } }), createConn());
      assert.deepEqual(got, { level: "grey", text: "Looking for the town \"home\"…" });
    });
  });

  describe("start failed", () => {
    it("shows the reason and points to the Log tab", () => {
      const got = statusLine(node("running", { node: { status: "running", start_error: "port busy" } }), createConn());
      assert.equal(got.level, "red");
      assert.ok(got.text.includes("port busy"));
      assert.ok(got.text.includes("Diagnostics"));
    });

    it("in the phone app the text does not point to a missing tab", () => {
      vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Linux; Android 14) MeshTownApp/Android" });
      const got = statusLine(node("running", { node: { status: "running", start_error: "port busy" } }), createConn());
      vi.unstubAllGlobals();
      assert.equal(got.text.split(" · ")[0], "Mesh Town couldn't start: port busy.");
    });

    it("empty reason falls through to no network", () => {
      const got = statusLine(node("running", { network: null, node: { status: "running", start_error: "" } }), createConn());
      assert.deepEqual(got, { level: "grey", text: "You haven't joined a town yet" });
    });
  });

  describe("network present", () => {
    it("direct — green dot, \"Sites open directly…\", label and member count", () => {
      const got = statusLine(node("running", { route: { state: "direct" }, peers: online(2) }), createConn());
      assert.equal(got.level, "green");
      assert.equal(got.text, "Sites open directly · family · 2 members online");
    });

    it("exit with an active exit — \"Sites open through …\", the name without an id", () => {
      const route = { state: "exit", exits: [{ id: "bbbb2222", name: "peer-one", active: true }] };
      const got = statusLine(node("running", { route, peers: online(0), transport: dht(true) }), createConn());
      assert.equal(got.level, "green");
      assert.match(got.text, /^Sites open through peer-one · family · /);
      assert.ok(!got.text.includes("bbbb2222"), got.text);
      assert.match(got.text, / · the other member is offline$/);
    });

    it("unavailable with one exit — red dot, \"is offline\"", () => {
      const route = { state: "unavailable", exits: [{ id: "bbbb2222", name: "peer-one" }] };
      const got = statusLine(node("running", { route }), createConn());
      assert.equal(got.level, "red");
      assert.match(got.text, /^peer-one is offline/);
      assert.ok(!got.text.includes("bbbb2222"), got.text);
    });

    it("unavailable with two exits — red dot, \"the chosen members are offline\"", () => {
      const route = { state: "unavailable", exits: [{ id: "a1" }, { id: "b2" }] };
      const got = statusLine(node("running", { route }), createConn());
      assert.equal(got.level, "red");
      assert.match(got.text, /offline/);
    });

    describe("members tail: three network states, direct route", () => {
      const HEAD = "Sites open directly · family · ";

      it("only the own row, directory connected — \"invite members\", green dot", () => {
        const got = statusLine(node("running", { peers: [SELF], transport: dht(true) }), createConn());
        assert.equal(got.level, "green");
        assert.equal(got.text, HEAD + "invite members");
      });

      it("only the own row, directory not connected — \"Loading…\", not \"invite\" and not \"only you so far\"", () => {
        const got = statusLine(node("running", { peers: [SELF], transport: dht(false) }), createConn());
        assert.equal(got.text, HEAD + "Loading…");
      });

      it("snapshot without transport — also \"Loading…\"", () => {
        const got = statusLine(node("running", { peers: [SELF] }), createConn());
        assert.equal(got.text, HEAD + "Loading…");
      });

      it("one other member offline, directory connected — \"the other member is offline\"", () => {
        const got = statusLine(node("running", { peers: [SELF, OFFLINE], transport: dht(true) }), createConn());
        assert.equal(got.text, HEAD + "the other member is offline");
      });

      it("two other members offline, directory connected — \"all other members are offline\"", () => {
        const got = statusLine(node("running", { peers: [SELF, OFFLINE, OFFLINE], transport: dht(true) }), createConn());
        assert.equal(got.text, HEAD + "all other members are offline");
      });

      it("other members offline, directory not connected — \"Loading…\"", () => {
        const got = statusLine(node("running", { peers: [SELF, OFFLINE, OFFLINE], transport: dht(false) }), createConn());
        assert.equal(got.text, HEAD + "Loading…");
      });

      it("another member online, directory not connected — \"1 member online\": loading does not override connectivity", () => {
        const got = statusLine(node("running", { peers: [SELF, ONLINE], transport: dht(false) }), createConn());
        assert.equal(got.text, HEAD + "1 member online");
      });
    });

    it("label null or empty — no empty network name and no \"null\"", () => {
      for (const label of [null, "", "  "]) {
        const got = statusLine(node("running", { network: { label } }), createConn());
        assert.ok(!got.text.includes("null"), got.text);
        assert.ok(!got.text.includes("undefined"), got.text);
        assert.ok(!got.text.includes("network \""), got.text);
      }
    });
  });
});

// An admin removed this computer: the node still reports the network, the header goes red.
describe("statusLine of a computer removed by an admin", () => {
  it("red_line_when_me_excluded", () => {
    const got = statusLine(node("running", { members: { me_excluded: true } }), createConn());
    assert.equal(got.level, "red");
    assert.match(got.text, /^Removed from the town "family" by an admin/);
  });

  it("an excluded node with refusals shows the removed line", () => {
    const refused = { names: ["peer-one"] };
    const got = statusLine(node("running", { members: { me_excluded: true } }), createConn(), null, null, refused);
    assert.equal(got.level, "red");
    assert.match(got.text, /^Removed from the town "family" by an admin/);
    assert.doesNotMatch(got.text, /^Sites won't open/);
  });

  describe("no_line_without_members", () => {
    it("members not given: the usual line of the network", () => {
      const got = statusLine(node("running"), createConn());
      assert.equal(got.level, "green");
      assert.match(got.text, /^Sites open directly/);
    });

    it("members null: the usual line of the network", () => {
      assert.match(statusLine(node("running"), createConn(), null).text, /^Sites open directly/);
    });

    it("members of a computer that is still listed: the usual line of the network", () => {
      const got = statusLine(node("running"), createConn(), membersReply());
      assert.equal(got.level, "green");
      assert.doesNotMatch(got.text, /Removed/);
    });
  });

  it("without a network the header says it is not joined", () => {
    const got = statusLine(node("running", { network: null }), createConn(), membersReply({ me_excluded: true }));
    assert.deepEqual(got, { level: "grey", text: "You haven't joined a town yet" });
  });

  it("a node that does not answer is still reported as such", () => {
    assert.deepEqual(statusLine(null, createConn(), membersReply({ me_excluded: true })), { level: "grey", text: "Mesh Town is not responding" });
  });
});

// `othersOnlineText(state)` takes the snapshot (`peers` + `transport`): three network phases — one wording for the header and Home.
describe("othersOnlineText", () => {
  // `peers` are functions: SELF/OFFLINE/ONLINE are declared at the bottom of the file, while `describe` reads the table when the module loads.
  const rows = [
    { others: "no other rows (only the own one)", peers: () => [SELF], noTransport: "Loading…", notJoined: "Loading…", joined: "invite members" },
    { others: "one other member offline", peers: () => [SELF, OFFLINE], noTransport: "Loading…", notJoined: "Loading…", joined: "the other member is offline" },
    { others: "two other members offline", peers: () => [SELF, OFFLINE, OFFLINE], noTransport: "Loading…", notJoined: "Loading…", joined: "all other members are offline" },
    { others: "one other member online", peers: () => [SELF, ONLINE], noTransport: "1 member online", notJoined: "1 member online", joined: "1 member online" },
  ];

  for (const row of rows) {
    describe(row.others, () => {
      it(`no transport in the snapshot — "${row.noTransport}"`, () => {
        assert.equal(othersOnlineText({ peers: row.peers() }), row.noTransport);
      });

      it(`directory not connected (joined: false) — "${row.notJoined}"`, () => {
        assert.equal(othersOnlineText({ peers: row.peers(), transport: dht(false) }), row.notJoined);
      });

      it(`directory connected (joined: true) — "${row.joined}"`, () => {
        assert.equal(othersOnlineText({ peers: row.peers(), transport: dht(true) }), row.joined);
      });
    });
  }

  describe("other members online — \"N members online\", directory does not matter", () => {
    it("pluralizes the count (2/5/21)", () => {
      assert.equal(othersOnlineText({ peers: online(2) }), "2 members online");
      assert.equal(othersOnlineText({ peers: online(5) }), "5 members online");
      assert.equal(othersOnlineText({ peers: online(21) }), "21 members online");
    });

    it("counts only others who are online — not itself, not offline; the plain \"N members online\", no word \"more\"", () => {
      assert.equal(othersOnlineText({ peers: online(1), transport: dht(true) }), "1 member online");
    });

    it("one online and one offline — only the online one is counted", () => {
      assert.equal(othersOnlineText({ peers: [SELF, OFFLINE, ONLINE], transport: dht(true) }), "1 member online");
    });
  });

  describe("snapshot edge cases", () => {
    it("peers not set, directory connected — \"invite members\": no other rows", () => {
      assert.equal(othersOnlineText({ transport: dht(true) }), "invite members");
    });

    it("peers empty, directory connected — the same \"invite members\"", () => {
      assert.equal(othersOnlineText({ peers: [], transport: dht(true) }), "invite members");
    });

    it("peers null, directory connected — the same \"invite members\"", () => {
      assert.equal(othersOnlineText({ peers: null, transport: dht(true) }), "invite members");
    });

    it("peers empty, no directory — \"Loading…\"", () => {
      assert.equal(othersOnlineText({ peers: [] }), "Loading…");
    });

    it("an offline member without the self field is also another member: \"the other member is offline\"", () => {
      assert.equal(othersOnlineText({ peers: [SELF, { online: false }], transport: dht(true) }), "the other member is offline");
    });

    it("only other members offline, no own row — \"the other member is offline\"", () => {
      assert.equal(othersOnlineText({ peers: [{ online: false }], transport: dht(true) }), "the other member is offline");
    });

    it("the header no longer says \"only you so far\" in any state", () => {
      for (const peers of [[SELF], [SELF, OFFLINE], [SELF, ONLINE], []]) {
        for (const transport of [undefined, dht(false), dht(true)]) {
          assert.doesNotMatch(othersOnlineText({ peers, transport }), /only you so far/);
        }
      }
    });
  });
});

describe("identityStrip", () => {
  const CONSEQUENCE = "If " + NET_NAME + " restarts now, members will see this computer as a new member.";

  it("identity is not temporary — null", () => {
    assert.equal(identityStrip(node("running", { node: { status: "running", identity: "persistent" } }), null), null);
    assert.equal(identityStrip(null, null), null);
  });

  it("identity texts: declined — no file, the raw reason only in details", () => {
    const got = identityStrip(temporary("declined"), { path: null, message: "the settings file is not used (--no-config)" });
    assert.equal(got.cls, "identity-strip-declined");
    assert.equal(got.text, NET_NAME + " runs without a settings file. It doesn't keep changes after a restart.");
    assert.equal(got.details, "the settings file is not used (--no-config)");
    assert.ok(!/JSON|--no-config/.test(got.text));
    assert.equal(identityStrip(temporary("declined"), null).details, undefined);
  });

  it("identity texts: file_preserved — the note, the consequence, the raw reason in details", () => {
    const got = identityStrip(temporary("file_preserved"), { message: "can't be rewritten" });
    assert.equal(got.cls, "identity-strip-preserved");
    assert.match(got.text, /^Mesh Town couldn't update the settings file\. It did not change the file/);
    assert.ok(got.text.endsWith("town. " + CONSEQUENCE), got.text);
    assert.equal(got.details, "can't be rewritten");
    assert.equal(identityStrip(temporary("file_preserved"), null).details, undefined);
  });

  it("identity texts: file problem — the path in brackets, field_errors joined with \"; \" in details", () => {
    const file = { path: "/etc/meshtown/config.json", message: "Couldn't parse JSON: error at line 1, column 3", field_errors: [{ path: "socks.port", message: "not a number" }, { path: "a", message: "b" }] };
    const got = identityStrip(temporary("bad_file"), file);
    assert.equal(got.cls, "identity-strip-problem");
    assert.equal(got.text, NET_NAME + " can't read its settings file (/etc/meshtown/config.json). " + CONSEQUENCE);
    assert.equal(got.details, "Couldn't parse JSON: error at line 1, column 3; Proxy port (SOCKS5 and HTTP) (socks.port): not a number; a: b");
    assert.ok(!/JSON|--no-config/.test(got.text));
  });

  it("file problem without a file or a path — no brackets, no details", () => {
    const got = identityStrip(temporary("bad_file"), null);
    assert.equal(got.text, NET_NAME + " can't read its settings file. " + CONSEQUENCE);
    assert.equal(got.details, undefined);
    assert.equal(identityStrip(temporary("bad_file"), { path: null, field_errors: [{ path: "x", message: "y" }] }).details, "x: y");
  });
});

function node(status, over = {}) {
  return {
    node: { status },
    network: { label: "family" },
    route: { state: "direct" },
    peers: [],
    ...over,
  };
}

function temporary(reason) {
  return { node: { status: "running", identity: "temporary", identity_reason: reason } };
}

// The snapshot's own row: "just me" — when `peers` has no other rows.
const SELF = { self: true, online: true };
// Other members: known but offline (a row from the address cache), and an online one.
const OFFLINE = { self: false, online: false };
const ONLINE = { self: false, online: true };

// The snapshot block about the address directory: `joined` — the node has joined the shared directory.
const dht = (joined, nodes = 0) => ({ dht: { joined, nodes } });

// The node itself and one offline member are not counted; `n` other members online.
function online(n) {
  const peers = [{ self: true, online: true }, { self: false, online: false }];
  for (let i = 0; i < n; i++) peers.push({ self: false, online: true });
  return peers;
}
