// Layout adapted from DeepTutor's MiniMonth (HKUDS/DeepTutor, Apache-2.0); see NOTICE.
import { ArrowLeft01Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons";
import { useEffect, useState } from "react";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

import { addMonths, monthGrid, sameMonth, startOfMonth, viewTitle, weekdayNames } from "./dates";

/** A small month to jump around; days with something on them get a dot. */
export function MiniMonth({
  anchor,
  today,
  range,
  busy,
  onPick,
}: {
  anchor: string;
  today: string;
  /** The week the main view shows, tinted (week view only). */
  range?: { from: string; to: string };
  /** Days that have at least one shown item. */
  busy: ReadonlySet<string>;
  onPick: (day: string) => void;
}) {
  const [month, setMonth] = useState(() => startOfMonth(anchor));
  useEffect(() => setMonth(startOfMonth(anchor)), [anchor]);

  return (
    <div>
      <div className="mb-2 flex items-center gap-1">
        <p className="flex-1 pl-1 text-sm font-semibold">{viewTitle("month", month)}</p>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Small calendar: previous month"
          onClick={() => setMonth(addMonths(month, -1))}
        >
          <Icon icon={ArrowLeft01Icon} />
        </Button>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Small calendar: next month"
          onClick={() => setMonth(addMonths(month, 1))}
        >
          <Icon icon={ArrowRight01Icon} />
        </Button>
      </div>
      <div className="grid grid-cols-7 gap-0.5 text-center">
        {weekdayNames(undefined, "narrow").map((d, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: narrow names repeat (T, S)
          <span key={i} className="grid h-7 place-content-center text-[11px] text-muted-foreground">
            {d}
          </span>
        ))}
        {monthGrid(month)
          .flat()
          .map((day) => {
            const isToday = day === today;
            const inRange = range !== undefined && day >= range.from && day <= range.to;
            return (
              <button
                key={day}
                type="button"
                onClick={() => onPick(day)}
                aria-current={isToday ? "date" : undefined}
                aria-label={day}
                className={cn(
                  "relative grid h-7 place-content-center rounded-full text-[11.5px] tabular-nums transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none",
                  !sameMonth(day, month) && "opacity-35",
                  inRange && !isToday && "rounded-md bg-primary/[0.06]",
                  isToday && "bg-primary font-semibold text-primary-foreground hover:bg-primary/85",
                )}
              >
                {Number(day.slice(8))}
                {busy.has(day) && !isToday && (
                  <span
                    aria-hidden
                    className="absolute bottom-0.5 left-1/2 size-1 -translate-x-1/2 rounded-full bg-muted-foreground/60"
                  />
                )}
              </button>
            );
          })}
      </div>
    </div>
  );
}
