// Draft preservation for the lock screen. Pure, so it is testable with
// `node --test`; the DOM wiring stays in `main.ts`.

export type Drafts = Record<string, string>;

/** Keeps non-empty values with an id, in the order given. */
export function collectDrafts(entries: Iterable<readonly [string, string]>): Drafts {
  const drafts: Drafts = {};
  for (const [id, value] of entries) {
    if (id !== "" && value !== "") drafts[id] = value;
  }
  return drafts;
}

/** Parses stored drafts. A malformed or non-object payload becomes empty. */
export function parseDrafts(raw: string | null): Drafts {
  if (!raw) return {};
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return {};
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return {};
  const drafts: Drafts = {};
  for (const [id, value] of Object.entries(parsed)) {
    if (typeof value === "string") drafts[id] = value;
  }
  return drafts;
}

/** Writes a draft only into an empty field, so typed text always wins. */
export function applyDrafts(
  drafts: Drafts,
  read: (id: string) => string,
  write: (id: string, value: string) => void,
): void {
  for (const [id, value] of Object.entries(drafts)) {
    if (read(id) === "") write(id, value);
  }
}
