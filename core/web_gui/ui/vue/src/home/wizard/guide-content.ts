// What the guide screen shows for a (scope, system, browser) answer. Pure functions, no framework imports.

import { PAC_INTRO_ROUTER } from "../../lan/nets-texts.ts";
import type { LanMode } from "../../lan/nets-view.ts";
import { ANDROID_INTRO, androidSteps, FIREFOX_STEPS, IOS_NO_APP } from "../../common/pac-texts.ts";
import { inTvPage } from "../browser/browser-setup.ts";
import type { BrowserId, OsId } from "../browser/browser-setup.ts";
import { pacBlock, PAC_OS_LIST } from "../browser/pac-setup.ts";
import type { ProxyScope } from "../browser/proxy-scope.ts";
import { UPDATE_ANDROID_DOWNLOAD_URL } from "../update-texts.ts";
import {
  ANDROID_APP_SMALL, ANDROID_WIFI_STEPS, DEVICE_LABELS, IOS_ROUTER_ITEM, IOS_ROUTER_LINK, IOS_SHARE_ITEM, IOS_VIA_COMPUTER, IOS_WIFI_STEPS, ROUTER_GUIDE_TITLE,
  SITE_DEVICES_URL, WIFI_ONLY_SMALL,
} from "./device-texts.ts";
import { isPhoneOs } from "./wizard-steps.ts";
import type { WizBrowser } from "./wizard-steps.ts";
import { ALL_APPS_BROWSER_STEPS, ALL_APPS_BROWSERS_TITLE, ALL_APPS_LINUX_SMALL, BROWSER_NAMES, WIZ_ALL_APPS_TITLE, WIZ_APP_ITEM, WIZ_CHECK_STEP, WIZ_GUIDE_TITLE, WIZ_ONE_BROWSER, WIZ_ONE_BROWSER_OTHER } from "./wizard-texts.ts";

export interface GuideStep {
  text: string;
  href?: string;
  link?: string;
}

export interface Guide {
  title: string;
  copy: boolean;
  intro: string;
  steps: GuideStep[];
  small: string[];
  browserTitle: string;
  browserSteps: string[];
  browserSmall: string[];
  toSystem: boolean;
  more: boolean;
  /** Show the address from the network list (a phone reaches the computer through it). */
  lanPac: boolean;
  /** The last item of every instruction: open the check page and read the result. */
  check: string;
}

const BLANK: Guide = { title: "", copy: false, intro: "", steps: [], small: [], browserTitle: "", browserSteps: [], browserSmall: [], toSystem: false, more: false, lanPac: false, check: "" };

const TILES: Record<OsId, BrowserId[]> = {
  mac: ["firefox", "safari", "chrome", "edge"],
  windows: ["firefox", "chrome", "edge"],
  linux: ["firefox", "chrome"],
  android: [],
  ios: [],
};

export function browserTiles(os: OsId): [WizBrowser, string][] {
  if (isPhoneOs(os)) return [];
  const ids: WizBrowser[] = [...TILES[os], "other"];
  return ids.map((id): [WizBrowser, string] => [id, BROWSER_NAMES[id]]);
}

export function defaultBrowser(os: OsId): WizBrowser {
  return TILES[os].includes("firefox") ? "firefox" : "other";
}

export function manualBrowser(b: WizBrowser): BrowserId {
  return b === "other" ? "chrome" : b;
}

function osLabel(os: OsId): string {
  return PAC_OS_LIST.find(([id]) => id === os)![1];
}

function phoneGuide(os: OsId): Guide {
  const title = WIZ_GUIDE_TITLE(osLabel(os));
  const steps = [{ text: WIZ_APP_ITEM, href: UPDATE_ANDROID_DOWNLOAD_URL }, ...androidSteps(inTvPage()).map((text) => ({ text }))];
  return { ...BLANK, title, intro: ANDROID_INTRO, steps };
}

function browserGuide(browser: WizBrowser, title: string): Guide {
  if (browser === "other") return { ...BLANK, title, copy: true, intro: WIZ_ONE_BROWSER_OTHER, toSystem: true };
  if (browser !== "firefox") return { ...BLANK, title, intro: WIZ_ONE_BROWSER(BROWSER_NAMES[browser]), toSystem: true };
  return { ...BLANK, title, copy: true, steps: FIREFOX_STEPS.map((text) => ({ text })), more: true };
}

function systemGuide(os: OsId): Guide {
  const block = pacBlock(os);
  return {
    ...BLANK, title: WIZ_ALL_APPS_TITLE(osLabel(os)), copy: true, more: true,
    steps: textSteps(block.steps), small: block.small,
    browserTitle: ALL_APPS_BROWSERS_TITLE, browserSteps: ALL_APPS_BROWSER_STEPS,
    browserSmall: os === "linux" ? [ALL_APPS_LINUX_SMALL] : [],
  };
}

function iosGuide(lan: LanMode): Guide {
  const title = WIZ_GUIDE_TITLE(osLabel("ios"));
  if (lan === "shared") return { ...BLANK, title, copy: true, lanPac: true, intro: IOS_VIA_COMPUTER, steps: textSteps(IOS_WIFI_STEPS), small: [WIFI_ONLY_SMALL] };
  const steps = [{ text: IOS_ROUTER_ITEM, href: SITE_DEVICES_URL, link: IOS_ROUTER_LINK }, { text: IOS_SHARE_ITEM }];
  return { ...BLANK, title, intro: IOS_NO_APP, steps };
}

function textSteps(texts: string[]): GuideStep[] {
  return texts.map((text) => ({ text }));
}

function routerPhoneGuide(os: OsId, title: string): Guide {
  if (os === "ios") return { ...BLANK, title, copy: true, intro: PAC_INTRO_ROUTER, steps: textSteps(IOS_WIFI_STEPS), small: [WIFI_ONLY_SMALL] };
  return { ...BLANK, title, copy: true, intro: PAC_INTRO_ROUTER, steps: textSteps(ANDROID_WIFI_STEPS), small: [WIFI_ONLY_SMALL, ANDROID_APP_SMALL] };
}

function routerGuide(os: OsId): Guide {
  const title = ROUTER_GUIDE_TITLE(DEVICE_LABELS[os]);
  if (isPhoneOs(os)) return routerPhoneGuide(os, title);
  return { ...systemGuide(os), title, intro: PAC_INTRO_ROUTER };
}

export function guideFor(scope: ProxyScope, os: OsId, browser: WizBrowser, lan: LanMode): Guide {
  return { ...pickGuide(scope, os, browser, lan), check: WIZ_CHECK_STEP };
}

function pickGuide(scope: ProxyScope, os: OsId, browser: WizBrowser, lan: LanMode): Guide {
  if (lan === "router") return routerGuide(os);
  if (os === "ios") return iosGuide(lan);
  if (isPhoneOs(os)) return phoneGuide(os);
  if (scope !== "browser") return systemGuide(os);
  return browserGuide(browser, WIZ_GUIDE_TITLE(browser === "other" ? "your browser" : BROWSER_NAMES[browser]));
}
