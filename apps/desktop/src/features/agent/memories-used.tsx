import { Link } from "@tanstack/react-router";

import type { MemoryRefDto } from "@/lib/ipc/bindings";

/** Confirmed memories the answer cited (uncited ones are not shown). */
export function MemoriesUsed({ memories }: { memories: MemoryRefDto[] }) {
  const cited = memories.filter((m) => m.cited).sort((a, b) => a.number - b.number);
  if (cited.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-xs text-muted-foreground">
        Using {cited.length} confirmed {cited.length === 1 ? "memory" : "memories"}
      </p>
      <div className="flex flex-wrap gap-1.5">
        {cited.map((m) => (
          <Link
            key={m.number}
            to="/library"
            search={{ tab: "memories" }}
            className="flex max-w-80 items-center gap-1.5 rounded-md border bg-card px-2 py-1 text-xs hover:bg-accent"
            title={m.memory.statement}
          >
            <span className="font-medium">M{m.number}</span>
            <span className="truncate text-muted-foreground">{m.memory.statement}</span>
          </Link>
        ))}
      </div>
    </div>
  );
}
