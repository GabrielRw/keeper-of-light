import {
  Brain02Icon,
  BubbleChatIcon,
  PaintBoardIcon,
  CalendarUpload01Icon,
  PencilEdit02Icon,
  QuoteDownIcon,
  UserCheck01Icon,
} from "@hugeicons/core-free-icons";
import { useCallback, useState } from "react";

import type { IconSvgElement } from "@/components/icon";
import type { CalendarItemDto_Serialize as CalendarItemDto, CalendarSourceDto } from "@/lib/ipc/bindings";

/** What each part of the library looks like on the calendar ("From this workspace"). */
export const SOURCES: {
  id: CalendarSourceDto;
  label: string;
  /** Short noun for aggregated chips: "3 memories". */
  noun: [one: string, many: string];
  icon: IconSvgElement;
  /** A `--cal-*` colour token from index.css. */
  color: string;
  on: boolean;
  hint: string;
}[] = [
  {
    id: "journal",
    label: "Journal entries",
    noun: ["entry", "entries"],
    icon: PencilEdit02Icon,
    color: "var(--cal-journal)",
    on: true,
    hint: "On the day you wrote them",
  },
  {
    id: "chat",
    label: "Agent chats",
    noun: ["chat", "chats"],
    icon: BubbleChatIcon,
    color: "var(--cal-chat)",
    on: true,
    hint: "On each day you talked",
  },
  {
    id: "memory",
    label: "Memories",
    noun: ["memory", "memories"],
    icon: Brain02Icon,
    color: "var(--cal-memory)",
    on: true,
    hint: "On the day you said it",
  },
  {
    id: "review",
    label: "Waiting for review",
    noun: ["to review", "to review"],
    icon: UserCheck01Icon,
    color: "var(--cal-review)",
    on: true,
    hint: "Suggested memories, on the day of their entry",
  },
  {
    id: "sample",
    label: "Writing samples",
    noun: ["sample", "samples"],
    icon: PaintBoardIcon,
    color: "var(--cal-sample)",
    on: false,
    hint: "Style Studio, on the day written or added",
  },
  {
    id: "mentioned",
    label: "Mentioned dates",
    noun: ["mention", "mentions"],
    icon: QuoteDownIcon,
    color: "var(--cal-mentioned)",
    on: true,
    hint: "Days your entries talk about, like “last Saturday”",
  },
  {
    id: "upcoming",
    label: "Upcoming",
    noun: ["plan", "plans"],
    icon: CalendarUpload01Icon,
    color: "var(--cal-upcoming)",
    on: true,
    hint: "Days your entries plan for, like “dentist on Thursday”",
  },
];

export const sourceMeta = (id: CalendarSourceDto) => SOURCES.find((s) => s.id === id) ?? SOURCES[0];

export const countLabel = (id: CalendarSourceDto, n: number) => {
  const [one, many] = sourceMeta(id).noun;
  return `${n} ${n === 1 ? one : many}`;
};

/** Memories and reviews are many small statements: one chip per day each. */
export const AGGREGATED: ReadonlySet<CalendarSourceDto> = new Set(["memory", "review"]);

const STORAGE_KEY = "pai.calendar.sources";

function readStored(): Record<string, boolean> {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as Record<string, boolean>) : {};
  } catch {
    return {};
  }
}

/** Which sources are shown. A UI preference, so it lives in localStorage. */
export function useSourceToggles() {
  const [shown, setShown] = useState<Record<CalendarSourceDto, boolean>>(() => {
    const stored = readStored();
    return Object.fromEntries(SOURCES.map((s) => [s.id, stored[s.id] ?? s.on])) as Record<
      CalendarSourceDto,
      boolean
    >;
  });
  const toggle = useCallback((id: CalendarSourceDto) => {
    setShown((prev) => {
      const next = { ...prev, [id]: !prev[id] };
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Private window or blocked storage: the toggle still works this session.
      }
      return next;
    });
  }, []);
  return { shown, toggle };
}

/** Items grouped by day, keeping their order (day, then time). */
export function byDay(items: CalendarItemDto[]): Map<string, CalendarItemDto[]> {
  const days = new Map<string, CalendarItemDto[]>();
  for (const item of items) {
    const list = days.get(item.date);
    if (list) list.push(item);
    else days.set(item.date, [item]);
  }
  return days;
}

/** The local day an item was written, from its own time and the calendar's day bucketing. */
export function writtenOn(item: CalendarItemDto): string {
  return item.writtenOn ?? item.date;
}

/** Where an item opens: the existing page that owns it. */
export function itemLink(
  item: CalendarItemDto,
):
  | { to: "/today"; search: { date: string; entry: string } }
  | { to: "/agent"; search: { c: string } }
  | { to: "/library"; search: { tab: "memories" | "review" } }
  | { to: "/style-studio"; search: Record<string, never> } {
  switch (item.source) {
    case "journal":
      return { to: "/today", search: { date: item.date, entry: item.id } };
    case "mentioned":
    case "upcoming":
      // The entry that mentions the day, on the day it was written.
      return { to: "/today", search: { date: writtenOn(item), entry: item.id } };
    case "chat":
      return { to: "/agent", search: { c: item.id } };
    case "memory":
      return { to: "/library", search: { tab: "memories" } };
    case "review":
      return { to: "/library", search: { tab: "review" } };
    case "sample":
      return { to: "/style-studio", search: {} };
  }
}
