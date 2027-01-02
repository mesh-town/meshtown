/* Texts of the step-by-step setup: progress, navigation, questions, guide titles and per-browser steps. */

import { NET_NAME } from "../../common/words.ts";
import { WHAT_QUESTION } from "./mode-texts.ts";
import { screenOf } from "./wizard-steps.ts";
import type { StepId, WizBrowser } from "./wizard-steps.ts";
import { NET_SUB_SERVICES } from "../../peers/peers-texts.ts";
import { HOME_WIZARD_STEP_EXIT, HOME_WIZARD_STRICT_Q } from "../home-card-texts.ts";

export const WIZ_PROGRESS = (n: number, m: number): string => `Step ${n} of ${m}`;
export const WIZ_BACK = "Back";
export const WIZ_STRIP_LABEL = "Setup steps";
export const WIZ_STEP_NAMES: Record<StepId, string> = {
  join: "Join", scope: "How to use", os: "System", mode: "Apps", browser: "Browser", strict: "When stopped", guide: "Set up", exit: "Exit", connect: "Connect", name: "Name", on: "Turn on",
};
export const WIZ_CHOICES_NAME = "Browser";
/** The name on the strip: the questions page is one item. */
export const wizStepName = (id: StepId): string => (screenOf(id) === "choices" ? WIZ_CHOICES_NAME : WIZ_STEP_NAMES[id]);
export const WIZ_NEXT = "Next";
export const WIZ_SKIP = "Skip this step";
export const CHECK_URL = "http://meshtown/";
export const WIZ_CHECK_STEP = `Open ${CHECK_URL} in this browser. If the page says "This browser is connected to ${NET_NAME}", the setup is complete.`;
export const WIZ_CHECK_BTN = "Check the browser";
export const WIZ_FINISH = "Finish";
export const WIZ_NAME_HINT = "Members see this name. Use a name they know, for example \u201cAnna, iPhone\u201d.";
export const WIZ_DEVICES_LEAD = "To reach your devices from other members, see ";
export const WIZ_DEVICES_LINK = NET_SUB_SERVICES;
export const WIZ_FINISH_NO_VPN = "Finish without the virtual network";

export const WIZ_Q_OS = "Which system are you setting up?";
export const WIZ_Q_DEVICE = "Which device are you connecting to the router?";
export const WIZ_Q_BROWSER = "Which browser do you use?";
/** Title of the Android "connect" step: it is always the last step of the app path. */
const WIZ_TURN_ON_LAST = "Last step: turn on the virtual network";
export const WIZ_QUESTIONS: Record<Exclude<StepId, "join" | "guide">, string> = {
  scope: WHAT_QUESTION,
  os: WIZ_Q_OS,
  mode: "Which apps should use the virtual network?",
  on: WIZ_TURN_ON_LAST,
  browser: WIZ_Q_BROWSER,
  strict: HOME_WIZARD_STRICT_Q,
  exit: HOME_WIZARD_STEP_EXIT,
  connect: WIZ_TURN_ON_LAST,
  name: "Name this phone",
};

export const WIZ_GUIDE_TITLE = (name: string): string => `Set up ${name}`;
export const BROWSER_NAMES: Record<WizBrowser, string> = { chrome: "Chrome", edge: "Edge", safari: "Safari", firefox: "Firefox", other: "Other" };

export const WIZ_COPY_ITEM = "Copy this setup address:";
export const WIZ_APP_LINK = "meshtown.apk";
export const WIZ_APP_ITEM = `On the phone, download the ${NET_NAME} app:`;
export const WIZ_EXIT_LIST_HINT = "Sites open through the member you choose.";
export const WIZ_EXIT_ALONE_TITLE = "Invite the first member";
export const WIZ_EXIT_ALONE_HINT = "You can choose an exit when a member joins.";
export const WIZ_EXIT_COMPUTER_TITLE = (net: string): string => `This computer in "${net}"`;
export const WIZ_EXIT_COMPUTER_LATER = "You can change this later in \"Towns\".";
export const WIZ_EXIT_DIRECT_WARN = "Sites open directly until you choose a member above.";
export const MANUAL_TOGGLE_HAND = "Set up by hand (if the steps above didn't work) ▸";
export const MANUAL_TOGGLE_HAND_OPEN = "Set up by hand (if the steps above didn't work) ▾";

export const WIZ_ALL_APPS_TITLE = (os: string): string => `Set up all apps on ${os}`;
export const ALL_APPS_BROWSERS_TITLE = "Browsers";
export const ALL_APPS_BROWSER_STEPS: string[] = [
  "Chrome, Edge, Safari, Opera, Brave and most other browsers use this system setting — there is nothing to change in them. If a browser was open, close it completely. Then open it again.",
  "Firefox: in \"Settings\", search for proxy. Click \"Advanced settings\" → \"Configure proxy\" (in older versions, \"Settings…\"). Check that \"Use system proxy settings\" is selected (it is the default).",
  `Opera: turn off its built-in VPN — otherwise sites bypass ${NET_NAME}.`,
];
export const ALL_APPS_LINUX_SMALL = "On Linux, Chrome and other Chromium-based browsers follow the GNOME or KDE proxy setting.";

export const WIZ_ONE_BROWSER = (name: string): string =>
  `${name} has no proxy setting of its own. It always uses the system proxy setting. To use ${NET_NAME} in ${name}, set up all apps on this computer.`;
export const WIZ_ONE_BROWSER_OTHER =
  "Most browsers (Opera, Brave, Vivaldi, Arc, Yandex Browser) have no proxy setting of their own. They use the system proxy setting, so set up all apps on this computer. If your browser has its own proxy setting (Firefox-based browsers do), paste the setup address into it instead.";
export const WIZ_TO_SYSTEM = "Set up for all apps";
