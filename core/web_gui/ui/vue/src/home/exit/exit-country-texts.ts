/* Texts of the exit choice by country: the tiles, the hint under the list and the "no exit is online" line. */

import { EXIT_DOWN_TAIL, EXIT_DOWN_TAIL_STRICT } from "../../common/words.ts";
import { countryName } from "./exit-list.ts";

export const EXIT_COUNTRY_UNKNOWN = "Country unknown";

export const anyExitText = (code: string): string => "Any in " + countryName(code);

export const anyMetaText = (any: { online: number; total: number; via: string | null }): string =>
  any.via === null ? `${any.online} of ${any.total} online` : "now through " + any.via;

export const countryHintText = (code: string, strict: boolean): string =>
  `Sites open through any online exit in ${countryName(code)}. If none is online, ` + (strict ? "sites don't open." : "sites open directly.");

export const noCountryExitText = (code: string, strict: boolean): string =>
  `No exit in ${countryName(code)} is online — ` + (strict ? EXIT_DOWN_TAIL_STRICT : EXIT_DOWN_TAIL);
