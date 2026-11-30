import { describe, expect, it } from "vitest";

import { addDays, addMonths, monthGrid, startOfWeek, step, viewRange, viewTitle, weekday } from "./dates";

describe("calendar dates", () => {
  it("does day arithmetic across months, years and leap days", () => {
    expect(addDays("2026-11-30", 1)).toBe("2026-12-01");
    expect(addDays("2027-01-01", -1)).toBe("2026-12-31");
    expect(addDays("2028-02-28", 1)).toBe("2028-02-29");
    expect(addMonths("2026-01-31", 1)).toBe("2026-02-01");
    expect(addMonths("2026-01-15", -1)).toBe("2025-12-01");
  });

  it("starts weeks on Monday", () => {
    expect(weekday("2026-11-16")).toBe(0);
    expect(weekday("2026-11-22")).toBe(6);
    expect(startOfWeek("2026-11-22")).toBe("2026-11-16");
    expect(startOfWeek("2026-11-16")).toBe("2026-11-16");
  });

  it("shows six full weeks for a month", () => {
    const grid = monthGrid("2026-11-22");
    expect(grid).toHaveLength(6);
    expect(grid[0][0]).toBe("2026-10-26");
    expect(grid[0][6]).toBe("2026-11-01");
    expect(grid[5][6]).toBe("2026-12-06");
  });

  it("loads the right range for each view", () => {
    expect(viewRange("month", "2026-11-22")).toEqual({ from: "2026-10-26", to: "2026-12-06" });
    expect(viewRange("week", "2026-11-19")).toEqual({ from: "2026-11-16", to: "2026-11-22" });
    expect(viewRange("agenda", "2026-02-10")).toEqual({ from: "2026-02-01", to: "2026-02-28" });
  });

  it("steps by week or month", () => {
    expect(step("week", "2026-11-19", 1)).toBe("2026-11-26");
    expect(step("month", "2026-11-19", -1)).toBe("2026-10-01");
  });

  it("titles a view without timezone drift", () => {
    expect(viewTitle("month", "2026-11-01", "en-GB")).toBe("November 2026");
    expect(viewTitle("week", "2026-11-19", "en-GB")).toBe("16 Nov – 22 Nov 2026");
  });
});
