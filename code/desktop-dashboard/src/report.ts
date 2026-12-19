// Pure formatting for the dashboard report page. No DOM, so it is testable
// with `node --test`.

export interface CategoryCount {
  category: string;
  count: number;
}

/** "0 B", "1.5 KB", "12.0 MB". Binary units, one decimal above 1 KB. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${Math.round(value)} B` : `${value.toFixed(1)} ${units[unit]}`;
}

/** "0m", "42m", "2h 05m". */
export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0m";
  const minutes = Math.round(ms / 60_000);
  const hours = Math.floor(minutes / 60);
  return hours === 0 ? `${minutes}m` : `${hours}h ${String(minutes % 60).padStart(2, "0")}m`;
}

/** Block counts, biggest first, ties by category name. */
export function topCategories(counts: Record<string, number>, limit = 10): CategoryCount[] {
  return Object.entries(counts)
    .map(([category, count]) => ({ category, count }))
    .filter((entry) => entry.count > 0)
    .sort((a, b) => b.count - a.count || a.category.localeCompare(b.category))
    .slice(0, limit);
}
