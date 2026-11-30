import type { CalendarItemDto_Serialize as CalendarItemDto, CalendarSourceDto } from "@/lib/ipc/bindings";

import { AGGREGATED } from "./sources";

export type Chip =
  | { kind: "item"; key: string; item: CalendarItemDto }
  | { kind: "group"; key: string; source: CalendarSourceDto; items: CalendarItemDto[] };

/**
 * What one day shows: entries, chats and samples one by one (in time order),
 * then one chip per aggregated source ("3 memories", "2 to review").
 */
export function dayChips(items: CalendarItemDto[]): Chip[] {
  const chips: Chip[] = [];
  const groups = new Map<CalendarSourceDto, CalendarItemDto[]>();
  for (const item of items) {
    if (AGGREGATED.has(item.source)) {
      const g = groups.get(item.source);
      if (g) g.push(item);
      else groups.set(item.source, [item]);
    } else {
      chips.push({ kind: "item", key: `${item.source}:${item.id}`, item });
    }
  }
  for (const source of ["memory", "review"] as const) {
    const g = groups.get(source);
    if (g) chips.push({ kind: "group", key: source, source, items: g });
  }
  return chips;
}

/** Fit `chips` into `max` lines: when they overflow, the last line says "+N more". */
export function fitChips(chips: Chip[], max: number): { shown: Chip[]; hidden: number } {
  if (chips.length <= max) return { shown: chips, hidden: 0 };
  const shown = chips.slice(0, Math.max(0, max - 1));
  return { shown, hidden: chips.length - shown.length };
}
