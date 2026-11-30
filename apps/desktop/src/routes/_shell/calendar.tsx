import { createFileRoute } from "@tanstack/react-router";

import { CalendarPage, localToday } from "@/features/calendar/calendar-view";
import { type CalendarView, isIsoDate } from "@/features/calendar/dates";

type CalendarSearch = { view?: CalendarView; date?: string };

const VIEWS: CalendarView[] = ["month", "week", "agenda"];

export const Route = createFileRoute("/_shell/calendar")({
  validateSearch: (search: Record<string, unknown>): CalendarSearch => ({
    ...(VIEWS.includes(search.view as CalendarView) && { view: search.view as CalendarView }),
    ...(isIsoDate(search.date) && { date: search.date }),
  }),
  component: Calendar,
});

/** Read-only calendar over the library: entries, chats, memories, reviews, samples. */
function Calendar() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  // The root route keeps raw search params, so a malformed one can still
  // reach here next to the validated ones: check again before date maths.
  const view = VIEWS.includes(search.view as CalendarView) ? (search.view as CalendarView) : "month";
  const anchor = isIsoDate(search.date) ? search.date : localToday();
  return (
    <CalendarPage
      view={view}
      anchor={anchor}
      onNavigate={(next) =>
        navigate({ search: (prev) => ({ ...prev, ...next }), replace: next.view === undefined })
      }
    />
  );
}
