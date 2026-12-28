/* The exits of one town by country — pure functions: the groups of the list and the "Any in …" tile. */

import { EXIT_COUNTRY_UNKNOWN } from "./exit-country-texts.ts";
import { countryName, notOffered } from "./exit-list.ts";
import type { ExitCandidate } from "./exit-list.ts";

export interface AnyExit {
  code: string;
  online: number;
  total: number;
  /** The member that carries the traffic of the chosen country now. */
  via: string | null;
}

export interface CountryGroup {
  code: string | null;
  /** `null` — the list has no countries, so it has no headings. */
  title: string | null;
  items: ExitCandidate[];
  any: AnyExit | null;
}

const codeOf = (item: ExitCandidate): string | null => item.country?.toUpperCase() || null;

const usable = (item: ExitCandidate): boolean => item.online && !item.blocked && !notOffered(item);

// "Any" needs a reason: two members to choose between, or the country is the choice.
function anyOf(code: string, items: ExitCandidate[], chosen: boolean): AnyExit | null {
  if (!chosen && items.length < 2) return null;
  const via = chosen ? (items.find((i) => i.active)?.label ?? null) : null;
  return { code, online: items.filter(usable).length, total: items.length, via };
}

function countryGroup(code: string, items: ExitCandidate[], chosen: string | null): CountryGroup {
  const own = items.filter((i) => codeOf(i) === code);
  return { code, title: countryName(code), items: own, any: anyOf(code, own, code === chosen) };
}

// Countries by their English name, then the members without a country. The chosen country stays without members.
export function countryGroups(items: ExitCandidate[], chosen: string | null): CountryGroup[] {
  const codes = new Set(items.map(codeOf).filter((c): c is string => c !== null));
  if (chosen) codes.add(chosen);
  if (!codes.size) return [{ code: null, title: null, items, any: null }];
  const groups = [...codes].map((code) => countryGroup(code, items, chosen)).sort((a, b) => a.title!.localeCompare(b.title!, "en"));
  const rest = items.filter((i) => codeOf(i) === null);
  return rest.length ? [...groups, { code: null, title: EXIT_COUNTRY_UNKNOWN, items: rest, any: null }] : groups;
}
