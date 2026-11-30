// Page layout (toolbar, rail, main view) adapted from DeepTutor's calendar
// (HKUDS/DeepTutor, web/features/calendar, Apache-2.0); see NOTICE.
import {
  ArrowLeft01Icon,
  ArrowRight01Icon,
  SidebarLeftIcon,
  SquareLock02Icon,
  Tick02Icon,
} from "@hugeicons/core-free-icons";
import { type CSSProperties, useMemo, useState } from "react";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import type { CalendarSourceDto, IpcError } from "@/lib/ipc/bindings";
import { useCalendarRange } from "@/lib/ipc/queries";
import { cn } from "@/lib/utils";

import { AgendaView } from "./agenda-view";
import { type CalendarView, step, viewRange, viewTitle } from "./dates";
import { MiniMonth } from "./mini-month";
import { MonthView } from "./month-view";
import { byDay, SOURCES, useSourceToggles } from "./sources";
import { WeekView } from "./week-view";

const VIEWS: { id: CalendarView; label: string }[] = [
  { id: "week", label: "Week" },
  { id: "month", label: "Month" },
  { id: "agenda", label: "Agenda" },
];

/** Today as this Mac's clock sees it, before the backend answers. */
export function localToday(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function CalendarPage({
  view,
  anchor,
  onNavigate,
}: {
  view: CalendarView;
  anchor: string;
  onNavigate: (next: { view?: CalendarView; date?: string }) => void;
}) {
  const range = viewRange(view, anchor);
  const query = useCalendarRange(range.from, range.to);
  const { shown, toggle } = useSourceToggles();
  const [railOpen, setRailOpen] = useState(true);
  const today = query.data?.today ?? localToday();

  // Placeholder data from the previous range is shown dimmed until the new one arrives.
  const stale = query.isPlaceholderData;
  const items = useMemo(() => (query.data?.items ?? []).filter((i) => shown[i.source]), [query.data, shown]);
  const days = useMemo(() => byDay(items), [items]);
  const counts = useMemo(() => {
    const c: Partial<Record<CalendarSourceDto, number>> = {};
    for (const i of query.data?.items ?? []) c[i.source] = (c[i.source] ?? 0) + 1;
    return c;
  }, [query.data]);
  const busy = useMemo(() => new Set(days.keys()), [days]);

  return (
    <div className="flex h-full min-h-0 flex-col text-[13px]">
      <div className="flex h-13 shrink-0 items-center gap-1 border-b px-3">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={railOpen ? "Hide the calendar panel" : "Show the calendar panel"}
          aria-pressed={railOpen}
          onClick={() => setRailOpen((o) => !o)}
          className={cn(railOpen && "bg-muted")}
        >
          <Icon icon={SidebarLeftIcon} />
        </Button>
        <Button variant="outline" size="sm" className="ml-1" onClick={() => onNavigate({ date: today })}>
          Today
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={view === "week" ? "Previous week" : "Previous month"}
          onClick={() => onNavigate({ date: step(view, anchor, -1) })}
        >
          <Icon icon={ArrowLeft01Icon} />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={view === "week" ? "Next week" : "Next month"}
          onClick={() => onNavigate({ date: step(view, anchor, 1) })}
        >
          <Icon icon={ArrowRight01Icon} />
        </Button>
        <h1 className="mx-2 truncate text-[19px] font-semibold tracking-tight tabular-nums">
          {viewTitle(view, anchor)}
        </h1>
        <div
          role="tablist"
          aria-label="Calendar view"
          className="ml-auto flex gap-0.5 rounded-[9px] bg-muted p-0.5"
        >
          {VIEWS.map((v) => (
            <button
              key={v.id}
              type="button"
              role="tab"
              aria-selected={view === v.id}
              onClick={() => onNavigate({ view: v.id })}
              className={cn(
                "h-[26px] rounded-[7px] px-3 text-[12.5px] text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none",
                view === v.id &&
                  "bg-background font-medium text-foreground shadow-xs ring-1 ring-foreground/5",
              )}
            >
              {v.label}
            </button>
          ))}
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        {railOpen && (
          <aside
            aria-label="Calendar panel"
            className="flex w-62 shrink-0 flex-col overflow-y-auto border-r px-4 pt-4 pb-3"
          >
            <MiniMonth
              anchor={anchor}
              today={today}
              range={view === "week" ? range : undefined}
              busy={busy}
              onPick={(day) => onNavigate({ date: day })}
            />
            <section className="mt-6">
              <h2 className="mb-1.5 px-0.5 text-xs font-medium text-muted-foreground">From this workspace</h2>
              <ul className="-mx-1">
                {SOURCES.map((s) => (
                  <li key={s.id}>
                    <label
                      title={s.hint}
                      style={{ "--ev": s.color } as CSSProperties}
                      className="flex h-[30px] w-full cursor-default items-center gap-2.5 rounded-md px-1.5 hover:bg-muted has-focus-visible:ring-2 has-focus-visible:ring-ring/50"
                    >
                      <input
                        type="checkbox"
                        className="peer sr-only"
                        checked={shown[s.id]}
                        onChange={() => toggle(s.id)}
                      />
                      <span
                        aria-hidden
                        className="grid size-3.5 shrink-0 place-items-center rounded-[4px] border-[1.5px] border-(--ev) text-white peer-checked:bg-(--ev)"
                      >
                        {shown[s.id] && <Icon icon={Tick02Icon} strokeWidth={3} className="size-2.5" />}
                      </span>
                      <span className="min-w-0 flex-1 truncate">{s.label}</span>
                      {counts[s.id] ? (
                        <span className="text-[11px] text-muted-foreground tabular-nums">{counts[s.id]}</span>
                      ) : null}
                      <Icon icon={s.icon} className="size-3.5 shrink-0 text-muted-foreground/70" />
                    </label>
                  </li>
                ))}
              </ul>
            </section>
            <p className="mt-auto flex items-start gap-1.5 px-0.5 pt-6 text-[11.5px] leading-relaxed text-muted-foreground">
              <Icon icon={SquareLock02Icon} className="mt-0.5 size-3.5 shrink-0" />
              Read-only. Built from your library on this Mac; nothing leaves it.
            </p>
          </aside>
        )}

        <main
          aria-busy={query.isFetching}
          className={cn("flex min-h-0 min-w-0 flex-1 flex-col transition-opacity", stale && "opacity-60")}
        >
          {query.isError ? (
            <CalendarProblem error={query.error} />
          ) : view === "month" ? (
            <MonthView
              anchor={anchor}
              today={today}
              days={days}
              onOpenDay={(day) => onNavigate({ view: "week", date: day })}
            />
          ) : view === "week" ? (
            <WeekView from={range.from} to={range.to} today={today} days={days} />
          ) : (
            <AgendaView anchor={anchor} today={today} days={days} />
          )}
        </main>
      </div>
    </div>
  );
}

function CalendarProblem({ error }: { error: IpcError }) {
  return (
    <div role="alert" className="flex flex-1 flex-col items-center justify-center gap-1 text-center text-sm">
      <p className="font-medium">
        {error.kind === "unavailable" ? "Your library isn't available" : "The calendar couldn't load"}
      </p>
      <p className="max-w-md text-muted-foreground">{error.message}</p>
    </div>
  );
}
