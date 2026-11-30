// Agenda layout adapted from DeepTutor's AgendaView (HKUDS/DeepTutor,
// Apache-2.0); see NOTICE.
import { Link } from "@tanstack/react-router";
import type { CSSProperties } from "react";

import { Icon } from "@/components/icon";
import type { CalendarItemDto_Serialize as CalendarItemDto } from "@/lib/ipc/bindings";
import { cn } from "@/lib/utils";

import { dayLabel, viewTitle } from "./dates";
import { itemDetail } from "./item-chip";
import { itemLink, sourceMeta } from "./sources";

/** Every day of the month that has something, newest last, one row per item. */
export function AgendaView({
  anchor,
  today,
  days,
}: {
  anchor: string;
  today: string;
  days: Map<string, CalendarItemDto[]>;
}) {
  const entries = [...days.entries()].filter(([, items]) => items.length > 0);
  if (entries.length === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-1 text-center text-sm text-muted-foreground">
        <p className="font-medium text-foreground">Nothing in {viewTitle("month", anchor)}</p>
        <p>Entries, chats and memories show up here on the day they happened.</p>
      </div>
    );
  }
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto max-w-4xl px-6 py-2">
        {entries.map(([day, items]) => {
          const label = dayLabel(day);
          const isToday = day === today;
          return (
            <section key={day} aria-label={day} className="flex gap-5 border-b py-3 last:border-b-0">
              <div className="flex w-16 shrink-0 flex-col items-start gap-0.5 pt-1">
                <span
                  aria-current={isToday ? "date" : undefined}
                  className={cn(
                    "inline-grid h-7 min-w-7 place-content-center rounded-full px-1 text-base font-semibold tabular-nums",
                    isToday && "bg-primary text-primary-foreground",
                  )}
                >
                  {label.day}
                </span>
                <span className="pl-1 text-[11px] text-muted-foreground">
                  {label.weekday} {label.month}
                </span>
              </div>
              <ul className="min-w-0 flex-1">
                {items.map((item) => {
                  const meta = sourceMeta(item.source);
                  return (
                    <li key={`${item.source}:${item.id}`}>
                      <Link
                        {...itemLink(item)}
                        style={{ "--ev": meta.color } as CSSProperties}
                        className="flex w-full items-center gap-3 rounded-md px-2 py-2 text-left transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
                      >
                        <span className="w-12 shrink-0 text-[11px] text-muted-foreground tabular-nums">
                          {item.time}
                        </span>
                        <Icon icon={meta.icon} className="size-4 shrink-0 text-(--ev)" />
                        <span
                          className={cn(
                            "min-w-0 flex-1 truncate text-[13px]",
                            item.superseded && "text-muted-foreground line-through",
                          )}
                        >
                          {item.label || meta.label}
                        </span>
                        <span className="max-w-[30%] shrink-0 truncate text-[11px] text-muted-foreground">
                          {itemDetail(item)}
                        </span>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </section>
          );
        })}
      </div>
    </div>
  );
}
