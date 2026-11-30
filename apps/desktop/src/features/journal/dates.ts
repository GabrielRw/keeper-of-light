// Formatting helpers. Dates come from Rust as `YYYY-MM-DD` (the user's local
// day at writing time) and instants as UTC milliseconds + the offset then.

/** "Monday 16 November" for a `YYYY-MM-DD` string, without timezone shifts. */
export function formatDay(isoDate: string, locale?: string): string {
  const [y, m, d] = isoDate.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    timeZone: "UTC",
  });
}

/** "08:04" as the clock showed when the entry was written (its own offset). */
export function formatTimeAtCapture(createdAtMs: number, utcOffsetMinutes: number, locale?: string): string {
  return new Date(createdAtMs + utcOffsetMinutes * 60_000).toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
    timeZone: "UTC",
  });
}

/**
 * "just now", "28 minutes ago" within the hour, else the clock time at
 * capture ("14:05"). Under each answer in the journal thread.
 */
export function formatSince(
  createdAtMs: number,
  utcOffsetMinutes: number,
  nowMs: number,
  locale?: string,
): string {
  const minutes = Math.floor((nowMs - createdAtMs) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60)
    return new Intl.RelativeTimeFormat(locale, { numeric: "always" }).format(-minutes, "minute");
  return formatTimeAtCapture(createdAtMs, utcOffsetMinutes, locale);
}
