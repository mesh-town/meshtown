// Texts of the site names on the "Shared services (ports)" page: the card "Sites I share" and the card "Sites shared with you".

export const SITES_MINE_TITLE = "Sites I share";
export const SITES_NET_TITLE = "Sites shared with you";
export const SITES_COL_SITE = "Site";
export const SITES_COL_PORTS = "Ports";
export const SITES_COL_MEMBER = "Member";
export const SITES_EMPTY_OWN = "— no site shared";
export const SITES_EMPTY_NET = "— no member has shared a site with you";
export const SITES_NO_PORTS = "—";

export const SITES_NAME_LABEL = "Site name";
export const SITES_NAME_PLACEHOLDER = "wiki.corp.example";
export const SITES_PORTS_LABEL = "Ports";
export const SITES_PORTS_DEFAULT = "443, 80";
export const SITES_SHARE = "Share site";
export const SITES_HINT_VISIBLE = "All members can see this name. Only the members you choose can open it.";
export const SITES_HINT_STOP = "When you stop sharing, open connections close at once.";

export const SITES_NAME_ERROR = "Write the name of the site.";
export const SITES_PORTS_ERROR = "Write 1 to 16 ports, each from 1 to 65535, for example 443, 80.";
export const SITES_AUDIENCE_ERROR = "Choose who can open the site.";

export const sitesTakenText = (name: string): string => "Site " + name + " is already shared.";
export const sitesNotSharedText = (name: string): string => "Site " + name + " is not shared.";
export const sitesEditTitleText = (name: string): string => "Edit site " + name;

export const SITES_STATE_UNKNOWN = "not checked yet";
export const SITES_STATE_TEXT: Record<string, string> = {
  ok: "the site answered",
  no_answer: "the site did not answer",
  unknown: SITES_STATE_UNKNOWN,
  closed_address: "The name leads to an address that cannot be shared. Turn off VPN mode on this computer to share this site.",
};

export const SITES_USE = "Use";
export const SITES_STOP_USING = "Stop using";
export const SITES_GONE = "The member does not share this site with you now.";
export const SITES_USED_NOTE = "Mesh Town opens it only through this member. If the member is offline, the site does not open.";
export const SITES_RESTART_BROWSER = "If the browser does not open this site, restart the browser.";

export const sitesUseTitleText = (name: string): string => "Use " + name + "?";
export const sitesUseBodyText = (name: string, member: string): string =>
  "All programs that use Mesh Town on this device will open " + name + " through " + member + ". Continue only if you expect this site from this member.";
export const sitesReplaceText = (member: string): string => "This replaces " + member + ".";
export const sitesTwoTownsText = (name: string, town: string): string =>
  name + " is also used in " + town + ". Mesh Town refuses it until you stop using one of them.";

export const SITES_LAST_TRY = "Last try: ";
export const SITES_REFUSAL_TEXT: Record<string, string> = {
  offline: "the member was offline",
  not_opened: "the member did not let you open this port",
  no_service: "the site did not answer the member",
  timed_out: "no answer in time",
  failed: "the connection failed",
};
