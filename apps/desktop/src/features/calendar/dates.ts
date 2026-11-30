// Calendar arithmetic on `YYYY-MM-DD` strings. Every computation runs in UTC
// so the user's timezone can never shift a day (dates come from Rust already
// bucketed with each item's own offset). Weeks start on Monday, like the
// domain (`LocalDate::weekday`, Monday = 0).

export type CalendarView = "month" | "week" | "agenda";

const ISO = /^\d{4}-\d{2}-\d{2}$/;

export const isIsoDate = (s: unknown): s is string => typeof s === "string" && ISO.test(s);

function toUtc(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, d));
}

function fromUtc(d: Date): string {
  return d.toISOString().slice(0, 10);
}

export function addDays(iso: string, n: number): string {
  const d = toUtc(iso);
  d.setUTCDate(d.getUTCDate() + n);
  return fromUtc(d);
}

/** Monday = 0 … Sunday = 6. */
export function weekday(iso: string): number {
  return (toUtc(iso).getUTCDay() + 6) % 7;
}

export const startOfWeek = (iso: string): string => addDays(iso, -weekday(iso));

export const startOfMonth = (iso: string): string => `${iso.slice(0, 7)}-01`;

export function addMonths(iso: string, n: number): string {
  const d = toUtc(startOfMonth(iso));
  d.setUTCMonth(d.getUTCMonth() + n);
  return fromUtc(d);
}

export const sameMonth = (a: string, b: string): boolean => a.slice(0, 7) === b.slice(0, 7);

export function daysInRange(from: string, to: string): string[] {
  const days: string[] = [];
  for (let d = from; d <= to; d = addDays(d, 1)) days.push(d);
  return days;
}

/** The six Monday-first weeks shown for the month containing `iso`. */
export function monthGrid(iso: string): string[][] {
  const first = startOfWeek(startOfMonth(iso));
  return Array.from({ length: 6 }, (_, w) => Array.from({ length: 7 }, (_, d) => addDays(first, w * 7 + d)));
}

/** The days a view loads for an anchor date. */
export function viewRange(view: CalendarView, anchor: string): { from: string; to: string } {
  if (view === "week") {
    const from = startOfWeek(anchor);
    return { from, to: addDays(from, 6) };
  }
  if (view === "agenda") {
    const from = startOfMonth(anchor);
    return { from, to: addDays(addMonths(from, 1), -1) };
  }
  const grid = monthGrid(anchor);
  return { from: grid[0][0], to: grid[5][6] };
}

/** The anchor one step before (-1) or after (+1) in a view. */
export function step(view: CalendarView, anchor: string, dir: -1 | 1): string {
  return view === "week" ? addDays(anchor, 7 * dir) : addMonths(anchor, dir);
}

/** "November 2026", or "16 – 22 Nov 2026" for a week. */
export function viewTitle(view: CalendarView, anchor: string, locale?: string): string {
  if (view !== "week") {
    return toUtc(anchor).toLocaleDateString(locale, { month: "long", year: "numeric", timeZone: "UTC" });
  }
  const { from, to } = viewRange("week", anchor);
  const opts = { day: "numeric", month: "short", timeZone: "UTC" } as const;
  const start = toUtc(from).toLocaleDateString(locale, opts);
  const end = toUtc(to).toLocaleDateString(locale, { ...opts, year: "numeric" });
  return `${start} – ${end}`;
}

/** "Mon", "Tue", … for Monday-first column heads. */
export function weekdayNames(locale?: string, style: "short" | "narrow" = "short"): string[] {
  // 2026-11-16 is a Monday.
  return Array.from({ length: 7 }, (_, i) =>
    toUtc(addDays("2026-11-16", i)).toLocaleDateString(locale, { weekday: style, timeZone: "UTC" }),
  );
}

/** "Monday 16" style label for agenda and week heads. */
export function dayLabel(iso: string, locale?: string): { weekday: string; day: number; month: string } {
  const d = toUtc(iso);
  return {
    weekday: d.toLocaleDateString(locale, { weekday: "short", timeZone: "UTC" }),
    day: d.getUTCDate(),
    month: d.toLocaleDateString(locale, { month: "short", timeZone: "UTC" }),
  };
}
