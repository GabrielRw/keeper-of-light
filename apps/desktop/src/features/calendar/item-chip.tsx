// Visual vocabulary adapted from DeepTutor's calendar (HKUDS/DeepTutor,
// web/features/calendar, Apache-2.0); see NOTICE. Rewritten for a read-only
// view on this app's components.
import { Link } from "@tanstack/react-router";
import type { CSSProperties } from "react";

import { Icon } from "@/components/icon";
import { KIND_LABEL } from "@/features/memory/kinds";
import type { CalendarItemDto_Serialize as CalendarItemDto, CalendarSourceDto } from "@/lib/ipc/bindings";
import { cn } from "@/lib/utils";

import { countLabel, itemLink, sourceMeta } from "./sources";

/** One line in a month cell: a coloured dot and a label (the time is in the tooltip). */
export function ItemChip({ item, className }: { item: CalendarItemDto; className?: string }) {
  const meta = sourceMeta(item.source);
  return (
    <Link
      {...itemLink(item)}
      style={{ "--ev": meta.color } as CSSProperties}
      title={`${meta.label} · ${item.time} · ${item.label}`}
      className={cn(
        "flex min-w-0 items-center gap-1.5 rounded-[4px] px-1.5 text-[11.5px] leading-[18px] hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none",
        className,
      )}
    >
      <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-(--ev)" />
      <span className="min-w-0 flex-1 truncate">{item.label || meta.label}</span>
    </Link>
  );
}

/** "3 memories": a tinted chip standing for many small items of one source. */
export function GroupChip({
  source,
  items,
  className,
}: {
  source: CalendarSourceDto;
  items: CalendarItemDto[];
  className?: string;
}) {
  const meta = sourceMeta(source);
  const preview = items
    .slice(0, 5)
    .map((i) => `• ${i.label}`)
    .join("\n");
  return (
    <Link
      {...itemLink(items[0])}
      style={{ "--ev": meta.color } as CSSProperties}
      title={`${meta.label}\n${preview}${items.length > 5 ? "\n…" : ""}`}
      className={cn(
        "flex min-w-0 items-center gap-1.5 rounded-[4px] border-l-2 border-(--ev) bg-[color-mix(in_srgb,var(--ev)_16%,var(--background))] px-1.5 text-[11.5px] leading-[18px] hover:bg-[color-mix(in_srgb,var(--ev)_24%,var(--background))] focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none",
        className,
      )}
    >
      <Icon icon={meta.icon} className="size-3 shrink-0 text-(--ev)" />
      <span className="min-w-0 truncate">{countLabel(source, items.length)}</span>
    </Link>
  );
}

/** What an item is, in a few words, for agenda and week rows. */
export function itemDetail(item: CalendarItemDto): string {
  switch (item.source) {
    case "chat":
      return `${item.count} message${item.count === 1 ? "" : "s"}`;
    case "memory":
    case "review": {
      const kind = item.memoryKind ? KIND_LABEL[item.memoryKind] : "Memory";
      return item.superseded ? `${kind} · replaced` : kind;
    }
    case "journal":
      return item.sessionId ? "Guided" : "Entry";
    case "sample":
      return "Writing sample";
    case "mentioned":
      return item.writtenOn ? `Mentioned on ${item.writtenOn}` : "Mentioned";
    case "upcoming":
      return item.writtenOn ? `Planned on ${item.writtenOn}` : "Planned";
  }
}
