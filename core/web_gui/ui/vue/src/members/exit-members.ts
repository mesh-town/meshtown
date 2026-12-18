/* What the member list means for the exit you chose: a warning when it was banned, left or is blocked here,
 * the exit list without banned members, and the header line / state panel that carry the warning. Pure functions. */

import { forDevice } from "../common/device.ts";
import { EXIT_DOWN_TAIL, EXIT_DOWN_TAIL_STRICT } from "../common/words.ts";
import type { NodeState } from "../core/api-types.ts";
import type { ExitCandidate } from "../home/exit/exit-list.ts";
import type { StatePanelView } from "../home/home-view.ts";
import type { StatusLine } from "../shell/status-line.ts";
import type { MemberRow, MembersReply } from "./members-types.ts";
import { displayNames } from "./members-ids.ts";

type ExitWarningKind = "removed" | "left" | "blocked";

export interface ExitWarning {
  id: string;
  kind: ExitWarningKind;
  text: string;
  hint: string;
}

const tailOf = (strict: boolean): string => " — " + (strict ? EXIT_DOWN_TAIL_STRICT : EXIT_DOWN_TAIL);
const WARNING_TAIL: Record<ExitWarningKind, string> = {
  removed: "was banned from the town",
  left: "left the town",
  blocked: "is blocked on this computer",
};

// Excluded wins over blocked: a banned member is reported as banned or left.
function kindOf(row: MemberRow | undefined): ExitWarningKind | null {
  if (!row) return null;
  if (row.status === "excluded") return row.excluded && row.excluded.how === "left" ? "left" : "removed";
  return isBlocked(row) ? "blocked" : null;
}

// Blocked here: by an explicit block.
function isBlocked(row: MemberRow): boolean {
  return !!row.blocked_by_me;
}

function warningOf(id: string, row: MemberRow | undefined, names: Record<string, string>, strict: boolean): ExitWarning | null {
  const kind = kindOf(row);
  if (!kind) return null;
  const name = names[id] || id.slice(0, 8);
  const what = name + " " + forDevice(WARNING_TAIL[kind]);
  return { id, kind, text: "Your exit " + what + tailOf(strict), hint: what + ". Choose another exit below." };
}

// `state` tells whether another chosen exit works (then the warning stays off) and whether sites may open directly.
export function exitWarning(chosen: string[], members: MembersReply | null | undefined, meExcluded: boolean, state?: Partial<NodeState> | null): ExitWarning | null {
  if (meExcluded || !members || state?.route?.state === "exit") return null;
  const strict = state?.socks?.strict === true;
  const names = displayNames(members);
  const byId = new Map(members.members.map((m) => [m.id_full, m]));
  const found = chosen.map((id) => warningOf(id, byId.get(id), names, strict));
  return found.find((w) => w !== null) || null;
}

// Banned members leave the list; blocked ones stay, marked.
export function memberExits(cands: ExitCandidate[], members: MembersReply | null | undefined): ExitCandidate[] {
  if (!members) return cands;
  const byId = new Map(members.members.map((m) => [m.id_full, m]));
  return cands.filter((c) => byId.get(c.idFull)?.status !== "excluded").map((c) => markBlocked(c, byId.get(c.idFull)));
}

function markBlocked(cand: ExitCandidate, row: MemberRow | undefined): ExitCandidate {
  return row && isBlocked(row) ? { ...cand, blocked: true } : cand;
}

// A green or red line is replaced by the warning; a grey one (starting, not responding) says more.
export function withExitWarning(line: StatusLine, w: ExitWarning | null): StatusLine {
  if (!w || line.level === "grey") return line;
  return { level: "red", text: w.text, alert: true };
}

export function warnPanel(panel: StatePanelView, w: ExitWarning | null): StatePanelView {
  if (!w || panel.level === "grey") return panel;
  const line = panel.line === undefined ? {} : { line: panel.line };
  return { level: "red", main: w.text, ...line, sub: "", actions: ["pick-other", "direct"] };
}
