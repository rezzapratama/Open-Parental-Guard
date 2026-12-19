import assert from "node:assert/strict";
import { test } from "node:test";
import { applyDrafts, collectDrafts, parseDrafts } from "./drafts.ts";

test("collectDrafts drops empty ids and values", () => {
  assert.deepEqual(
    collectDrafts([
      ["a", "isi"],
      ["", "tanpa id"],
      ["b", ""],
      ["c", "lain"],
    ]),
    { a: "isi", c: "lain" },
  );
});

test("parseDrafts tolerates bad input", () => {
  assert.deepEqual(parseDrafts(null), {});
  assert.deepEqual(parseDrafts(""), {});
  assert.deepEqual(parseDrafts("{rusak"), {});
  assert.deepEqual(parseDrafts("[1,2]"), {});
  assert.deepEqual(parseDrafts('"teks"'), {});
  assert.deepEqual(parseDrafts('{"a":"x","b":3,"c":null}'), { a: "x" });
});

test("applyDrafts fills only empty fields", () => {
  const fields: Record<string, string> = { a: "", b: "sudah diketik" };
  const existing = new Set(["a", "b"]);
  applyDrafts(
    { a: "draft", b: "draft lama", c: "tidak ada field" },
    (id) => fields[id] ?? "",
    (id, value) => {
      if (existing.has(id)) fields[id] = value;
    },
  );
  assert.deepEqual(fields, { a: "draft", b: "sudah diketik" });
});
