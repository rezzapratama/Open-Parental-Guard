// App catalog rules: labels, search, grouping and bulk selection. Pure, so
// they are testable with `node --test` without a DOM.

export const APP_CATEGORIES = ["social", "video", "games", "messaging", "education", "other"] as const;

export const CATEGORY_LABELS: Record<string, string> = {
  social: "sosial",
  video: "video",
  games: "game",
  messaging: "pesan",
  education: "edukasi",
  other: "lainnya",
};

/** The fields the catalog rules need. `AppCatalogEntry` satisfies this. */
export interface CatalogApp {
  id: string;
  name: string;
  category: string;
  domains: readonly string[];
}

export function categoryLabel(category: string): string {
  return CATEGORY_LABELS[category] ?? category;
}

/** Search matches the name, the category or any of the app's domains. */
export function filterApps<T extends CatalogApp>(apps: readonly T[], query: string): T[] {
  const q = query.trim().toLowerCase();
  if (q === "") return [...apps];
  return apps.filter(
    (app) =>
      app.name.toLowerCase().includes(q) ||
      app.category.toLowerCase().includes(q) ||
      app.domains.some((domain) => domain.toLowerCase().includes(q)),
  );
}

function categoryRank(category: string): number {
  const index = APP_CATEGORIES.indexOf(category as (typeof APP_CATEGORIES)[number]);
  return index === -1 ? APP_CATEGORIES.length : index;
}

/** Groups by category, known categories first, then alphabetical. */
export function groupByCategory<T extends CatalogApp>(apps: readonly T[]): Array<[string, T[]]> {
  const groups = new Map<string, T[]>();
  for (const app of apps) {
    const bucket = groups.get(app.category);
    if (bucket) bucket.push(app);
    else groups.set(app.category, [app]);
  }
  return [...groups.entries()].sort(
    ([a], [b]) => categoryRank(a) - categoryRank(b) || a.localeCompare(b),
  );
}

/** A group's "select all" state: checked when all are blocked, mixed when some. */
export function bulkState(
  blocked: ReadonlySet<string>,
  apps: readonly CatalogApp[],
): { checked: boolean; indeterminate: boolean } {
  const count = apps.filter((app) => blocked.has(app.id)).length;
  return {
    checked: apps.length > 0 && count === apps.length,
    indeterminate: count > 0 && count < apps.length,
  };
}

/** Returns a new blocked-id set after blocking or unblocking a whole group. */
export function toggleAll(
  blocked: ReadonlySet<string>,
  apps: readonly CatalogApp[],
  on: boolean,
): Set<string> {
  const ids = new Set(blocked);
  for (const app of apps) {
    if (on) ids.add(app.id);
    else ids.delete(app.id);
  }
  return ids;
}
