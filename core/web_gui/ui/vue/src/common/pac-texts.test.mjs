/* Texts of the "Connect the browser" card and of stopping the node (`pac-texts.ts`): verbatim values —
 * the card markup, the "Settings" section and the confirmation dialog are checked against them. The product name
 * comes from `NET_NAME`, the rest are literals. */

import { describe, it } from "vitest";
import assert from "node:assert/strict";
import { NET_NAME } from "./words.ts";
import * as texts from "./pac-texts.ts";
import {
  ANDROID_INTRO, ANDROID_STEPS, IOS_NO_APP,
  HOST_COPY_ARIA, LINUX_SMALL, LINUX_STEPS, MAC_SMALL, MAC_STEPS, MANUAL_BROWSER_HINT, MANUAL_BROWSER_HINT_NO_SAFARI, MANUAL_INTRO_BASE,
  MANUAL_TAIL_LINUX, MANUAL_TAIL_MAC, MANUAL_TAIL_WINDOWS, MANUAL_TOGGLE, MANUAL_TOGGLE_OPEN, OS_LABEL, WIZARD_AGAIN,
  PAC_ADDR_LABEL, PAC_COPY_ARIA, PAC_COPY_FALLBACK, PAC_INTRO, PAC_NO_EXIT_NOTE, PAC_TITLE, PAC_WHY, confirmStopText, stoppedNote,
  WINDOWS_SMALL, WINDOWS_STEPS,
} from "./pac-texts.ts";

describe("card header", () => {
  it("PAC_TITLE — \"Connect the browser to <product name>\"", () => {
    assert.equal(PAC_TITLE, "Connect the browser to " + NET_NAME);
  });

  it("PAC_INTRO — enter the address once, no password needed", () => {
    assert.equal(
      PAC_INTRO,
      `Enter this address once in your computer's proxy settings. After that, the browser opens sites through ${NET_NAME} automatically whenever you choose an exit. You don't need a password.`,
    );
  });
});

describe("auto-config address", () => {
  it("PAC_ADDR_LABEL — label before the address", () => {
    assert.equal(PAC_ADDR_LABEL, "Setup address (PAC):");
  });

  it("PAC_WHY — why the address is needed", () => {
    assert.equal(PAC_WHY, `The browser uses this address to learn which sites to open through ${NET_NAME}.`);
  });

  it("PAC_COPY_FALLBACK — clipboard unavailable: without the words \"in the step\"", () => {
    assert.equal(PAC_COPY_FALLBACK, "Couldn't copy. Select the address, then copy it by hand.");
    assert.ok(!PAC_COPY_FALLBACK.includes("in the step"), "the PAC address is outside the steps, there are no words \"in the step\"");
  });

  it("PAC_NO_EXIT_NOTE — while \"Directly\" is chosen, sites open directly", () => {
    assert.equal(PAC_NO_EXIT_NOTE, `While "Choose an exit" is set to "Directly, without an exit", sites open directly. That's expected.`);
  });
});

describe("system choice", () => {
  it("OS_LABEL — label of the button group", () => {
    assert.equal(OS_LABEL, "Your system:");
  });

  it("the old placeholders for Windows and phones are no longer among the exports", () => {
    assert.ok(!("WINDOWS_SOON" in texts), "Windows has real steps now");
    assert.ok(!("PHONE_SOON" in texts), "the phone is split into Android and iOS");
  });
});

describe("Windows steps", () => {
  it("WINDOWS_STEPS — four steps verbatim (the copy-address step is drawn by the wizard)", () => {
    assert.deepEqual(WINDOWS_STEPS, [
      "Open \"Settings\" → \"Network & internet\" → \"Proxy\".",
      "Next to \"Use setup script\", click \"Set up\".",
      "Turn on \"Use setup script\". Paste the address into \"Script address\". Click \"Save\".",
      "If \"Use a proxy server\" under \"Manual proxy setup\" is on (for example, from earlier " + NET_NAME + " instructions), turn it off.",
    ]);
  });

  it("WINDOWS_SMALL — one small line for Windows 10", () => {
    assert.deepEqual(WINDOWS_SMALL, [
      "On Windows 10: open \"Settings\" → \"Network & Internet\" → \"Proxy\". Turn on \"Use setup script\". Paste the address into \"Script address\". Click \"Save\".",
    ]);
  });
});

describe("phone texts", () => {
  it("ANDROID_INTRO — on Android the phone joins by itself", () => {
    assert.equal(
      ANDROID_INTRO,
      `On Android, ${NET_NAME} is an app. The phone joins the town without this computer.`,
    );
  });

  it("ANDROID_STEPS — four steps after the app download line, verbatim", () => {
    assert.deepEqual(ANDROID_STEPS, [
      "Open the downloaded file. If Android asks, allow your browser to install apps.",
      "On this computer, create an invite for the phone: \"Invite to this town\" below → \"Invite a member\". Send the invite to the phone. Each invite works once.",
      "In the app, tap \"Join with an invite\" and paste the invite.",
      "Choose an exit. Tap \"Connect\" at the bottom of the screen.",
    ]);
  });

  it("IOS_NO_APP — no app, but a router or a computer on the same Wi‑Fi works", () => {
    assert.equal(
      IOS_NO_APP,
      `There is no ${NET_NAME} app for iPhone and iPad. They can still open sites through ${NET_NAME} if it runs on your router or on a computer on the same Wi‑Fi.`,
    );
  });
});

describe("manual setup", () => {
  it("MANUAL_TOGGLE — expand button with an arrow", () => {
    assert.equal(MANUAL_TOGGLE, "Not working? Set up by hand ▸");
    assert.equal(MANUAL_TOGGLE_OPEN, "Not working? Set up by hand ▾");
    assert.equal(WIZARD_AGAIN, "Open step-by-step setup");
    assert.equal(MANUAL_BROWSER_HINT, "Firefox uses its own settings. Choose it below. The steps are the same for Chrome, Edge and Safari.");
  });

  describe("hint above the browser buttons — on macOS with Safari, on other systems without it", () => {
    it("MANUAL_BROWSER_HINT — the old text for macOS, Safari is named", () => {
      assert.equal(MANUAL_BROWSER_HINT, "Firefox uses its own settings. Choose it below. The steps are the same for Chrome, Edge and Safari.");
      assert.ok(MANUAL_BROWSER_HINT.includes("Safari"));
    });

    it("MANUAL_BROWSER_HINT_NO_SAFARI — for Windows, Linux and phone: Safari is not named", () => {
      assert.equal(MANUAL_BROWSER_HINT_NO_SAFARI, "Firefox uses its own settings. Choose it below. The steps are the same for Chrome and Edge.");
      assert.ok(!MANUAL_BROWSER_HINT_NO_SAFARI.includes("Safari"), "there is no Safari button outside macOS — nothing to mention");
    });

    it("both hints start with the same Firefox phrase, but they are different texts", () => {
      const firefox = "Firefox uses its own settings. Choose it below.";
      assert.ok(MANUAL_BROWSER_HINT.startsWith(firefox));
      assert.ok(MANUAL_BROWSER_HINT_NO_SAFARI.startsWith(firefox));
      assert.notEqual(MANUAL_BROWSER_HINT_NO_SAFARI, MANUAL_BROWSER_HINT);
    });
  });

  describe("manual block intro — common part and a per-system tail", () => {
    it("MANUAL_INTRO_BASE — for programs without the setup address: server, port, SOCKS5", () => {
      assert.equal(
        MANUAL_INTRO_BASE,
        `Some apps can't use the setup address. Enter the server and port. Set the proxy type to "SOCKS5". An app set up this way can't connect while ${NET_NAME} is stopped. The "Keep sites closed" choice does not apply to it.`,
      );
      assert.ok(MANUAL_INTRO_BASE.endsWith(" does not apply to it."));
    });

    it("MANUAL_TAIL_MAC — turn off \"Automatic Proxy Configuration\" if it was turned on by the steps above", () => {
      assert.equal(MANUAL_TAIL_MAC, "If you turned on \"Automatic Proxy Configuration\" in the steps above, turn it off first.");
    });

    it("MANUAL_TAIL_LINUX — switch auto-config to manual mode", () => {
      assert.equal(
        MANUAL_TAIL_LINUX,
        "If you chose \"Automatic\" in the steps above, change it to \"Manual\" first.",
      );
    });

    it("MANUAL_TAIL_LINUX — names the item of the Linux steps: \"Automatic\"", () => {
      assert.ok(MANUAL_TAIL_LINUX.includes("\"Automatic\""), "the item is named as in the steps above");
      assert.ok(LINUX_STEPS[1].includes("\"Automatic\""), "the same item is in the Linux steps");
    });

    it("MANUAL_TAIL_WINDOWS — names the item of the Windows steps: \"Use setup script\"", () => {
      assert.equal(MANUAL_TAIL_WINDOWS, "If you turned on \"Use setup script\" in the steps above, turn it off first.");
      assert.ok(WINDOWS_STEPS[2].includes("\"Use setup script\""), "the same item is in the Windows steps");
    });

    it("the old shared MANUAL_INTRO is no longer among the exports", () => {
      assert.ok(!("MANUAL_INTRO" in texts), "MANUAL_INTRO was replaced by MANUAL_INTRO_BASE and three tails");
    });
  });
});

describe("labels of the \"Copy address\" buttons for screen readers", () => {
  it("PAC_COPY_ARIA — copies the PAC address", () => {
    assert.equal(PAC_COPY_ARIA, "Copy the setup address (PAC)");
  });

  it("HOST_COPY_ARIA — copies the proxy address (manual block)", () => {
    assert.equal(HOST_COPY_ARIA, "Copy the proxy address");
  });

  it("the labels differ, but both start with \"Copy the\" and name the address", () => {
    assert.notEqual(PAC_COPY_ARIA, HOST_COPY_ARIA);
    for (const label of [PAC_COPY_ARIA, HOST_COPY_ARIA]) {
      assert.ok(label.startsWith("Copy the") && label.includes("address"), "the screen reader name is a clear command: " + label);
    }
  });
});

describe("stopping the node", () => {
  const OPEN = `While ${NET_NAME} is stopped, sites in the browser open directly, without an exit.`;
  const CLOSED = `While ${NET_NAME} is stopped, sites in the browser don't open. Local addresses still open.`;
  const VPN = " The virtual network turns off too: apps connect directly.";
  const VPN_STRICT = ` Apps in the virtual network stay offline until ${NET_NAME} starts again.`;
  const BACK = " After Mesh Town starts, everything works again in about 15 seconds.";
  const TRAY = ` To start it again, click the ${NET_NAME} icon near the clock and choose "Start ${NET_NAME}".`;
  const APP = ` To start it again, open the ${NET_NAME} app.`;
  const cases = [
    [{ strict: false, vpn: false }, OPEN],
    [{ strict: true, vpn: false }, CLOSED],
    [{ strict: false, vpn: true }, OPEN + VPN],
    [{ strict: true, vpn: true }, CLOSED + VPN_STRICT],
  ];

  it.each(cases)("%j — the note (tray and app) and the dialog say only the real outcome", (f, outcome) => {
    assert.equal(stoppedNote(f, false), outcome + BACK + TRAY);
    assert.equal(stoppedNote(f, true), outcome + BACK + APP);
    assert.equal(confirmStopText(f), `Stop ${NET_NAME}? ` + outcome + BACK);
  });

  it("without the VPN no word about vpn, block or bypass; the other mode is not mentioned", () => {
    for (const strict of [false, true]) {
      for (const t of [stoppedNote({ strict, vpn: false }, false), stoppedNote({ strict, vpn: false }, true), confirmStopText({ strict, vpn: false })]) {
        assert.ok(!/vpn|block|bypass/i.test(t), t);
        if (strict) assert.ok(!t.includes("directly, without an exit"), t);
        else assert.ok(!/strict|don't open/.test(t), t);
      }
    }
  });

  it("with the VPN the sentence appears exactly once", () => {
    assert.equal(stoppedNote({ strict: false, vpn: true }, false).split("The virtual network turns off too: apps connect directly.").length, 2);
    assert.equal(confirmStopText({ strict: true, vpn: true }).split("Apps in the virtual network stay offline until Mesh Town starts again.").length, 2);
    assert.ok(!confirmStopText({ strict: true, vpn: true }).includes("turns off too"));
  });
});

describe("proxy scope choice", () => {
  it("the old question and answers are gone (the tiles of the wizard replaced them)", () => {
    for (const k of ["SCOPE_QUESTION", "SCOPE_SYSTEM", "SCOPE_BROWSER"]) assert.ok(!(k in texts), k);
  });

  it("FIREFOX_STEPS — Settings, Network Settings, the automatic URL, OK; no copy step", () => {
    assert.deepEqual(texts.FIREFOX_STEPS, [
      "In Firefox, open \"Settings\" → \"General\". Scroll to \"Network Settings\".",
      "Click \"Settings…\".",
      "Choose \"Automatic proxy configuration URL\". Paste the address into the field below it.",
      "Click \"OK\".",
    ]);
  });

  it("the Other-browser texts point to the system setting and to a proxy extension", () => {
    assert.match(texts.OTHER_BROWSER_NO_PROXY, /use the system proxy setting/);
    assert.match(texts.OTHER_BROWSER_EXTENSION, /proxy extension/);
    assert.match(texts.OTHER_BROWSER_SAFARI, /Safari has no proxy extensions/);
  });
});

describe("macOS steps", () => {
  it("MAC_STEPS — five steps verbatim, no copy step (OK in Latin letters, as in the system)", () => {
    assert.deepEqual(MAC_STEPS, [
      "Open \"System Settings\" → \"Network\". Choose your connection (Wi‑Fi or Ethernet).",
      "Click \"Details…\". Open \"Proxies\".",
      `If \"SOCKS proxy\" is on (for example, from earlier ${NET_NAME} instructions), turn it off.`,
      "Turn on \"Automatic Proxy Configuration\" (in some versions, \"Auto Proxy Configuration\"). Paste the address into the \"URL\" field.",
      "Click \"OK\".",
    ]);
  });

  it("MAC_SMALL — two small lines: tied to the connection, and the path for macOS 12", () => {
    assert.deepEqual(MAC_SMALL, [
      "The setting applies to one connection: if you switch between Wi‑Fi and Ethernet, repeat it for the other one.",
      "On macOS 12 and earlier: \"Network\" → \"Advanced…\" → \"Proxies\".",
    ]);
  });
});

describe("Linux steps", () => {
  it("LINUX_STEPS — three steps, no copy step, steps 1–2 as for GNOME 45 and newer", () => {
    assert.equal(LINUX_STEPS.length, 3, "one less than before: the copy step moved out of the list");
    assert.deepEqual(LINUX_STEPS.slice(0, 2), [
      "Open \"Settings\" → \"Network\" → \"Proxy\".",
      "Turn on \"Network Proxy\". In the \"Configuration\" list, choose \"Automatic\". Paste the address into the \"Configuration URL\" field.",
    ]);
  });

  it("LINUX_STEPS[2] — \"Save\" in the window header and a caveat: GNOME 44 has no \"Save\" button", () => {
    assert.equal(
      LINUX_STEPS[2],
      "Click \"Save\" in the window header. GNOME 44 has no \"Save\" button: the address takes effect immediately.",
    );
  });

  it("LINUX_SMALL[0] — GNOME 43 and earlier: the path through the gear, \"Automatic\", \"Configuration URL\", no \"Save\"", () => {
    assert.equal(
      LINUX_SMALL[0],
      "On GNOME 43 and earlier: open \"Settings\" → \"Network\". In the \"Network Proxy\" row, click the gear. Choose \"Automatic\". Paste the address into the \"Configuration URL\" field. There is no \"Save\" button: the address takes effect immediately.",
    );
  });

  it("LINUX_SMALL[0] — the old window and field names of GNOME 43 (\"Options…\", \"Automatic configuration URL\") are gone", () => {
    assert.ok(!LINUX_SMALL[0].includes("Options…"));
    assert.ok(!LINUX_SMALL[0].includes("Automatic configuration URL"));
  });

  it("LINUX_SMALL — two small lines: GNOME 43 and earlier, KDE (KDE unchanged)", () => {
    assert.equal(LINUX_SMALL.length, 2);
    assert.equal(
      LINUX_SMALL[1],
      "On KDE: \"System Settings\" → \"Network & Connectivity\" → \"Wi\u2011Fi & Internet\" (in Plasma 5 — \"Network Settings\") → \"Proxy\" → \"Use proxy configuration URL\".",
    );
  });

  it("LINUX_SMALL — \"Wi\u2011Fi\" with a non-breaking hyphen U+2011, as in the macOS steps", () => {
    const kde = LINUX_SMALL[1];
    assert.ok(kde.includes("Wi\u2011Fi"), "the KDE footnote has a non-breaking hyphen");
    assert.ok(!kde.includes("Wi-Fi"), "there is no plain hyphen in \"Wi-Fi\"");
  });
});

describe("non-breaking hyphen in \"Wi\u2011Fi\"", () => {
  it("no card text has \"Wi-Fi\" with an ASCII hyphen", () => {
    const strings = Object.values(texts).flat().filter((v) => typeof v === "string");
    assert.ok(strings.length > 20, "all string exports are collected");
    for (const s of strings) assert.ok(!s.includes("Wi-Fi"), "plain hyphen in: " + s);
  });
});

describe("type of the step constants", () => {
  it("all step arrays are non-empty arrays of strings", () => {
    for (const list of [MAC_STEPS, MAC_SMALL, LINUX_STEPS, LINUX_SMALL, WINDOWS_STEPS, ANDROID_STEPS, texts.FIREFOX_STEPS]) {
      assert.ok(Array.isArray(list) && list.length > 0, "an array of strings");
      assert.ok(list.every((s) => typeof s === "string" && s.length > 0), "every string is non-empty");
    }
  });

  it("no OS step list starts with the copy-address step (the card draws its own address row)", () => {
    for (const list of [MAC_STEPS, LINUX_STEPS, texts.FIREFOX_STEPS, WINDOWS_STEPS, ANDROID_STEPS]) {
      assert.ok(!list[0].includes("Copy address"), "first step: " + list[0]);
    }
  });
});

describe("the tunnel texts", () => {
  it("say nothing about blocking or bypassing, and do not narrow the tunnel to the web", () => {
    const all = Object.values(texts).flatMap((v) => (typeof v === "function" ? [v("x")] : [v])).flat();
    const tunnel = Object.entries(texts).filter(([k]) => /^(MODE_|TUNNEL_)/.test(k)).map(([, v]) => (typeof v === "function" ? v("x") : v));
    assert.ok(tunnel.length >= 15 && all.length > tunnel.length);
    for (const t of tunnel) assert.ok(!/block|bypass|web only/i.test(t), t);
  });

  it("the switch note says rights are asked once", () => {
    assert.match(texts.TUNNEL_SWITCH_NOTE, /once/);
    assert.match(texts.TUNNEL_SWITCH_NOTE, /after a restart/);
    assert.doesNotMatch(texts.TUNNEL_SWITCH_NOTE, /password/);
    assert.match(texts.TUNNEL_STATE_STARTING, /allow it/);
  });

  it("no VPN text on the page calls it a tunnel", () => {
    for (const [name, v] of Object.entries(texts)) {
      if (!/^(MODE_|TUNNEL_)/.test(name)) continue;
      const outs = typeof v === "function" ? [v("x"), v(null)] : [v];
      for (const o of outs) assert.doesNotMatch(String(o), /tunnel/i, name);
    }
  });
});
