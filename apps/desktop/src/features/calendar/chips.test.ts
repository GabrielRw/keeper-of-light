import { describe, expect, it } from "vitest";

import type { CalendarItemDto_Serialize as CalendarItemDto } from "@/lib/ipc/bindings";

import { dayChips, fitChips } from "./chips";
import { itemLink } from "./sources";

const item = (source: CalendarItemDto["source"], id: string): CalendarItemDto => ({
  source,
  id,
  date: "2026-11-16",
  time: "10:00",
  atMs: 0,
  label: id,
  scope: null,
  memoryKind: null,
  sessionId: null,
  count: 1,
  superseded: false,
  writtenOn: null,
});

describe("mentioned and upcoming days", () => {
  it("open the entry on the day it was written, not the day it names", () => {
    const upcoming = { ...item("upcoming", "e1"), date: "2026-11-19", writtenOn: "2026-11-16" };
    expect(itemLink(upcoming)).toEqual({ to: "/today", search: { date: "2026-11-16", entry: "e1" } });
    expect(dayChips([upcoming, item("journal", "e2")]).map((c) => c.kind)).toEqual(["item", "item"]);
  });
});

describe("day chips", () => {
  it("lists entries one by one and groups memories and reviews", () => {
    const chips = dayChips([
      item("memory", "m1"),
      item("journal", "j1"),
      item("review", "r1"),
      item("chat", "c1"),
      item("memory", "m2"),
    ]);
    expect(chips.map((c) => (c.kind === "item" ? c.item.id : `${c.source}×${c.items.length}`))).toEqual([
      "j1",
      "c1",
      "memory×2",
      "review×1",
    ]);
  });

  it("keeps the last line for '+N more' when chips overflow", () => {
    const chips = dayChips(["a", "b", "c", "d", "e"].map((id) => item("journal", id)));
    expect(fitChips(chips, 5).hidden).toBe(0);
    const fit = fitChips(chips, 3);
    expect(fit.shown).toHaveLength(2);
    expect(fit.hidden).toBe(3);
  });
});
