// Month grid layout adapted from DeepTutor's MonthView (HKUDS/DeepTutor,
// Apache-2.0); see NOTICE. Read-only here: no drag, no creation.
import type { CalendarItemDto_Serialize as CalendarItemDto } from "@/lib/ipc/bindings";
import { cn } from "@/lib/utils";

import { dayChips, fitChips } from "./chips";
import { monthGrid, sameMonth, weekdayNames } from "./dates";
import { GroupChip, ItemChip } from "./item-chip";

const LINES = 4;

export function MonthView({
  anchor,
  today,
  days,
  onOpenDay,
}: {
  anchor: string;
  today: string;
  days: Map<string, CalendarItemDto[]>;
  /** Open a day in the week view (its number, or "+N more"). */
  onOpenDay: (day: string) => void;
}) {
  const weeks = monthGrid(anchor);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="grid grid-cols-7 border-b py-1.5 text-center text-[11.5px] text-muted-foreground">
        {weekdayNames().map((d) => (
          <div key={d}>{d}</div>
        ))}
      </div>
      <div className="grid min-h-0 flex-1 grid-rows-6">
        {weeks.map((week) => (
          <div key={week[0]} className="grid min-h-[5.5rem] grid-cols-7">
            {week.map((day) => {
              const outside = !sameMonth(day, anchor);
              const isToday = day === today;
              const { shown, hidden } = fitChips(dayChips(days.get(day) ?? []), LINES);
              const n = Number(day.slice(8));
              return (
                <div
                  key={day}
                  data-outside={outside || undefined}
                  className={cn(
                    "flex min-w-0 flex-col gap-px overflow-hidden border-r border-b px-1 pb-1 last:border-r-0",
                    outside && "bg-muted/45",
                  )}
                >
                  <div className="flex h-8 items-center px-1">
                    <button
                      type="button"
                      onClick={() => onOpenDay(day)}
                      aria-label={`Open the week of ${day}`}
                      aria-current={isToday ? "date" : undefined}
                      className={cn(
                        "grid h-6 min-w-6 place-content-center rounded-full px-1.5 text-[12.5px] tabular-nums transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none",
                        outside && "text-muted-foreground",
                        isToday && "bg-primary font-semibold text-primary-foreground hover:bg-primary/85",
                      )}
                    >
                      {n === 1 ? `${monthShort(day)} 1` : n}
                    </button>
                  </div>
                  {shown.map((chip) =>
                    chip.kind === "item" ? (
                      <ItemChip key={chip.key} item={chip.item} />
                    ) : (
                      <GroupChip key={chip.key} source={chip.source} items={chip.items} />
                    ),
                  )}
                  {hidden > 0 && (
                    <button
                      type="button"
                      onClick={() => onOpenDay(day)}
                      className="self-start rounded px-1.5 text-left text-[11px] text-muted-foreground hover:text-foreground"
                    >
                      {hidden} more
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}

function monthShort(day: string): string {
  const [y, m] = day.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, 1)).toLocaleDateString(undefined, { month: "short", timeZone: "UTC" });
}
