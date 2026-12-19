import assert from "node:assert/strict";
import { test } from "node:test";
import { formatBytes, formatDuration, topCategories } from "./report.ts";

test("formatBytes uses binary units and keeps zero readable", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(-5), "0 B");
  assert.equal(formatBytes(512), "512 B");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(12 * 1024 * 1024), "12.0 MB");
});

test("formatDuration shows minutes below an hour", () => {
  assert.equal(formatDuration(0), "0m");
  assert.equal(formatDuration(42 * 60_000), "42m");
  assert.equal(formatDuration(2 * 3_600_000 + 5 * 60_000), "2h 05m");
});

test("topCategories drops zero counts, sorts and caps", () => {
  const counts = { web_blocked: 0, app_blocked: 3, downtime: 7, porn: 3 };
  assert.deepEqual(topCategories(counts, 3), [
    { category: "downtime", count: 7 },
    { category: "app_blocked", count: 3 },
    { category: "porn", count: 3 },
  ]);
});
