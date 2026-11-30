import { Link } from "@tanstack/react-router";
import { ArrowLeft01Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";

import { Button } from "@/components/ui/button";
import { useJournalDays } from "@/lib/ipc/queries";
import { formatDay } from "./dates";

/**
 * Moves between days that have entries. `date` is the day being shown,
 * `isToday` whether that is today.
 */
export function DayNavigator({ date, isToday }: { date: string; isToday: boolean }) {
  const days = useJournalDays();
  // Newest first, as returned by Rust. Today may not be in the list yet.
  const dates = days.data?.map((d) => d.date) ?? [];
  const older = dates.find((d) => d < date);
  const newer = [...dates].reverse().find((d) => d > date);

  const arrow = "size-9 rounded-lg text-muted-foreground hover:text-foreground [&_svg]:size-[1.15rem]";
  return (
    <nav aria-label="Journal days" className="flex items-center">
      <Button variant="ghost" size="icon" className={arrow} disabled={!older} asChild={!!older}>
        {older ? (
          <Link
            to="/today"
            search={{ date: older }}
            aria-label={`Previous day with entries: ${formatDay(older)}`}
          >
            <Icon icon={ArrowLeft01Icon} strokeWidth={1.5} />
          </Link>
        ) : (
          <span aria-hidden>
            <Icon icon={ArrowLeft01Icon} strokeWidth={1.5} />
          </span>
        )}
      </Button>
      <h2 className="sr-only">{isToday ? `Today, ${formatDay(date)}` : formatDay(date)}</h2>
      <Button variant="ghost" size="icon" className={arrow} disabled={isToday} asChild={!isToday}>
        {isToday ? (
          <span aria-hidden>
            <Icon icon={ArrowRight01Icon} strokeWidth={1.5} />
          </span>
        ) : (
          <Link
            to="/today"
            search={newer ? { date: newer } : {}}
            aria-label={newer ? `Next day with entries: ${formatDay(newer)}` : "Back to today"}
          >
            <Icon icon={ArrowRight01Icon} strokeWidth={1.5} />
          </Link>
        )}
      </Button>
    </nav>
  );
}
