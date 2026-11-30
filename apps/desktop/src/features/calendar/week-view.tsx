import { Link } from "@tanstack/react-router";
import type { CSSProperties } from "react";

import { Icon } from "@/components/icon";
import type { CalendarItemDto_Serialize as CalendarItemDto } from "@/lib/ipc/bindings";
import { cn } from "@/lib/utils";

import { dayChips } from "./chips";
import { daysInRange, dayLabel } from "./dates";
import { itemDetail } from "./item-chip";
import { countLabel, itemLink, sourceMeta } from "./sources";

/**
 * Seven columns, one card per item. Items are moments, not durations, so a
 * time grid would be mostly empty: a list per day reads better.
 */
export function WeekView({
  from,
  to,
  today,
  days,
}: {
  from: string;
  to: string;
  today: string;
  days: Map<string, CalendarItemDto[]>;
}) {
  return (
    <div className="grid min-h-0 flex-1 grid-cols-7">
      {daysInRange(from, to).map((day) => {
        const label = dayLabel(day);
        const isToday = day === today;
        const chips = dayChips(days.get(day) ?? []);
        return (
          <section
            key={day}
            aria-label={day}
            className="flex min-h-0 min-w-0 flex-col border-r last:border-r-0"
          >
            <header className="flex items-center gap-1.5 border-b px-2.5 py-2">
              <span className="text-[11.5px] text-muted-foreground">{label.weekday}</span>
              <span
                aria-current={isToday ? "date" : undefined}
                className={cn(
                  "grid h-6 min-w-6 place-content-center rounded-full px-1 text-sm font-medium tabular-nums",
                  isToday && "bg-primary text-primary-foreground",
                )}
              >
                {label.day}
              </span>
            </header>
            <div className="min-h-0 flex-1 overflow-y-auto">
              <ul className="flex flex-col gap-1.5 p-1.5">
                {chips.map((chip) => {
                  if (chip.kind === "item") return <WeekCard key={chip.key} item={chip.item} />;
                  const meta = sourceMeta(chip.source);
                  return (
                    <li key={chip.key}>
                      <Link
                        {...itemLink(chip.items[0])}
                        style={{ "--ev": meta.color } as CSSProperties}
                        className="block rounded-md border-l-2 border-(--ev) bg-[color-mix(in_srgb,var(--ev)_12%,var(--background))] px-2 py-1.5 text-xs hover:bg-[color-mix(in_srgb,var(--ev)_20%,var(--background))]"
                      >
                        <span className="flex items-center gap-1.5 font-medium">
                          <Icon icon={meta.icon} className="size-3.5 shrink-0 text-(--ev)" />
                          {countLabel(chip.source, chip.items.length)}
                        </span>
                        <ul className="mt-1 flex flex-col gap-0.5 text-muted-foreground">
                          {chip.items.slice(0, 4).map((i) => (
                            <li
                              key={i.id}
                              className={cn("line-clamp-2", i.superseded && "line-through opacity-70")}
                            >
                              {i.label}
                            </li>
                          ))}
                          {chip.items.length > 4 && <li>…and {chip.items.length - 4} more</li>}
                        </ul>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </div>
          </section>
        );
      })}
    </div>
  );
}

function WeekCard({ item }: { item: CalendarItemDto }) {
  const meta = sourceMeta(item.source);
  return (
    <li>
      <Link
        {...itemLink(item)}
        title={`${meta.label} · ${itemDetail(item)}`}
        style={{ "--ev": meta.color } as CSSProperties}
        className="block rounded-md border bg-card px-2 py-1.5 text-xs transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
      >
        <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
          <Icon icon={meta.icon} className="size-3.5 shrink-0 text-(--ev)" />
          <span className="tabular-nums">{item.time}</span>
        </span>
        <span className="mt-0.5 line-clamp-3 text-foreground">{item.label || meta.label}</span>
      </Link>
    </li>
  );
}
