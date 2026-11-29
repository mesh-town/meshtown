/* Guard for the town wording: the app name is never glued to the word "town", and the people-network words stay clear of
 * the forbidden phrases ("town members", "town devices"). Texts are read from the sources of every `*-texts.ts` and `words.ts`
 * with `NET_NAME` substituted. */
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "vitest";
import { NET_NAME } from "./words.ts";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

function textFiles(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return textFiles(path);
    return /(-texts|^words)\.ts$/.test(name) ? [path] : [];
  });
}

const sources = textFiles(SRC).map((path) => ({
  path,
  text: readFileSync(path, "utf8").replace(/["`]\s*\+\s*NET_NAME\s*\+\s*["`]|\$\{NET_NAME\}|NET_NAME\s*\+\s*["`]|["`]\s*\+\s*NET_NAME/g, NET_NAME),
}));

function hits(re) {
  return sources.flatMap((s) => (re.test(s.text) ? [s.path] : []));
}

describe("town words guard", () => {
  it("finds the text sources", () => {
    assert.ok(sources.length > 10);
  });

  it("the app name is not followed by town / is in / can be in", () => {
    const re = new RegExp(NET_NAME + " (town|is in|can be in)");
    assert.deepEqual(hits(re), []);
  });

  it("no \"town members\" and no \"town devices\"", () => {
    assert.deepEqual(hits(/town (members|devices)/i), []);
  });
});
