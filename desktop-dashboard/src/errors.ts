// Error text for the dashboard. Pure, so it is testable with `node --test`.

/** "Menyimpan pilihan gagal: <detail>". Names the operation that failed. */
export function fail(operation: string, e: unknown): string {
  const detail = e instanceof Error ? e.message : String(e);
  return `${operation} gagal: ${detail}`;
}
