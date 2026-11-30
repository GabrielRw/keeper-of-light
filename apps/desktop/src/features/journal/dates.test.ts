import { describe, expect, it } from "vitest";

import { formatDay, formatSince, formatTimeAtCapture } from "./dates";

describe("journal dates", () => {
  it("formats a local day without shifting it by the viewer's timezone", () => {
    expect(formatDay("2026-11-16", "en-GB")).toBe("Monday 16 November");
    expect(formatDay("2026-01-01", "en-GB")).toBe("Thursday 1 January");
  });

  it("shows the time as the clock read when the entry was written", () => {
    // 2026-11-16T07:04Z written in Paris (UTC+1) → 08:04, wherever it is viewed.
    const ms = Date.UTC(2026, 10, 16, 7, 4);
    expect(formatTimeAtCapture(ms, 60, "en-GB")).toBe("08:04");
    expect(formatTimeAtCapture(ms, -300, "en-GB")).toBe("02:04");
  });

  it("says how long ago within the hour, then the clock time", () => {
    const ms = Date.UTC(2026, 10, 16, 7, 4);
    expect(formatSince(ms, 60, ms + 20_000, "en-GB")).toBe("just now");
    expect(formatSince(ms, 60, ms + 28 * 60_000, "en-GB")).toBe("28 minutes ago");
    expect(formatSince(ms, 60, ms + 61 * 60_000, "en-GB")).toBe("08:04");
  });
});
