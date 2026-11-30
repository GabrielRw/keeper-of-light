import { Link } from "@tanstack/react-router";

import { formatDay } from "@/features/journal/dates";
import type { EvidenceDto } from "@/lib/ipc/bindings";

/** The journal entries an answer was given; cited ones first and emphasised. */
export function Sources({ evidence }: { evidence: EvidenceDto[] }) {
  if (evidence.length === 0) return null;
  const sorted = [...evidence].sort((a, b) => Number(b.cited) - Number(a.cited) || a.number - b.number);
  const cited = evidence.filter((e) => e.cited).length;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-xs text-muted-foreground">
        {cited > 0
          ? `Based on ${cited} ${cited === 1 ? "entry" : "entries"}`
          : "No entry cited — these were searched"}
      </p>
      <div className="flex flex-wrap gap-1.5">
        {sorted.map((e) => (
          <Link
            key={e.number}
            to="/today"
            search={{ date: e.entry.localDate, entry: e.entry.id }}
            className={`flex max-w-64 items-center gap-1.5 rounded-md border px-2 py-1 text-xs hover:bg-accent ${
              e.cited ? "bg-card" : "border-dashed text-muted-foreground"
            }`}
            title={e.entry.text}
          >
            <span className="font-medium">{e.number}</span>
            <span className="shrink-0">{formatDay(e.entry.localDate).split(" ").slice(0, 3).join(" ")}</span>
            <span className="truncate text-muted-foreground">{e.entry.text}</span>
          </Link>
        ))}
      </div>
    </div>
  );
}
