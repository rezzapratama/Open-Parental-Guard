import assert from "node:assert/strict";
import { test } from "node:test";
import { bulkState, categoryLabel, filterApps, groupByCategory, toggleAll } from "./catalog.ts";

const apps = [
  { id: "a", name: "TikTok", category: "video", domains: ["tiktok.com"] },
  { id: "b", name: "WhatsApp", category: "messaging", domains: ["whatsapp.com", "wa.me"] },
  { id: "c", name: "Roblox", category: "games", domains: ["roblox.com"] },
  { id: "d", name: "Duolingo", category: "education", domains: ["duolingo.com"] },
  { id: "e", name: "Threads", category: "social", domains: ["threads.net"] },
  { id: "f", name: "Unknown", category: "custom", domains: ["example.test"] },
];

test("filterApps matches name, category and domain, case-insensitively", () => {
  assert.deepEqual(
    filterApps(apps, "whats").map((app) => app.id),
    ["b"],
  );
  assert.deepEqual(
    filterApps(apps, "GAME").map((app) => app.id),
    ["c"],
  );
  assert.deepEqual(
    filterApps(apps, "wa.me").map((app) => app.id),
    ["b"],
  );
  assert.deepEqual(filterApps(apps, "  ").length, apps.length);
  assert.deepEqual(filterApps(apps, "zzz"), []);
});

test("filterApps does not mutate the input", () => {
  const before = apps.map((app) => app.id);
  filterApps(apps, "tiktok");
  assert.deepEqual(
    apps.map((app) => app.id),
    before,
  );
});

test("groupByCategory puts known categories in order, then the rest", () => {
  assert.deepEqual(
    groupByCategory(apps).map(([category]) => category),
    ["social", "video", "games", "messaging", "education", "custom"],
  );
});

test("groupByCategory keeps every app in its own group", () => {
  const groups = groupByCategory(apps);
  const total = groups.reduce((sum, [, entries]) => sum + entries.length, 0);
  assert.equal(total, apps.length);
});

test("bulkState reports checked, mixed and empty groups", () => {
  assert.deepEqual(bulkState(new Set(["a", "b"]), apps.slice(0, 2)), {
    checked: true,
    indeterminate: false,
  });
  assert.deepEqual(bulkState(new Set(["a"]), apps.slice(0, 2)), {
    checked: false,
    indeterminate: true,
  });
  assert.deepEqual(bulkState(new Set(), apps.slice(0, 2)), {
    checked: false,
    indeterminate: false,
  });
  assert.deepEqual(bulkState(new Set(), []), { checked: false, indeterminate: false });
});

test("toggleAll blocks or unblocks only the given group", () => {
  const blocked = new Set(["f"]);
  assert.deepEqual([...toggleAll(blocked, apps.slice(0, 2), true)].sort(), ["a", "b", "f"]);
  assert.deepEqual([...toggleAll(blocked, apps.slice(0, 2), false)], ["f"]);
  assert.deepEqual([...blocked], ["f"], "input set is not mutated");
});

test("categoryLabel translates known categories only", () => {
  assert.equal(categoryLabel("social"), "sosial");
  assert.equal(categoryLabel("custom"), "custom");
});
