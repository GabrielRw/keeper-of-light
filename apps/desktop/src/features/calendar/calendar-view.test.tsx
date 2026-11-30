import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { CalendarItemDto_Serialize as Item } from "@/lib/ipc/bindings";

const listCalendarRange = vi.fn();
vi.mock("@/lib/ipc/bindings", () => ({
  commands: { listCalendarRange: (...a: unknown[]) => listCalendarRange(...a) },
}));
// Routing pieces are not under test here.
vi.mock("@tanstack/react-router", () => ({
  Link: ({ children, to }: { children: ReactNode; to: string }) => <a href={to}>{children}</a>,
}));

const { CalendarPage } = await import("./calendar-view");

const item = (extra: Partial<Item>): Item => ({
  source: "journal",
  id: "0190f000-0000-7000-8000-000000000001",
  date: "2026-11-16",
  time: "08:04",
  atMs: 0,
  label: "Morning run by the canal",
  scope: "private_only",
  memoryKind: null,
  sessionId: null,
  count: 1,
  superseded: false,
  writtenOn: null,
  ...extra,
});

function renderPage(view: "month" | "week" | "agenda" = "month") {
  const onNavigate = vi.fn();
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <CalendarPage view={view} anchor="2026-11-22" onNavigate={onNavigate} />
    </QueryClientProvider>,
  );
  return { onNavigate };
}

beforeEach(() => {
  localStorage.clear();
  listCalendarRange.mockReset();
  listCalendarRange.mockImplementation(async (from: string, to: string) => ({
    from,
    to,
    today: "2026-11-22",
    items: [
      item({}),
      item({ source: "chat", id: "c1", time: "21:10", label: "Le parc", count: 4 }),
      item({ source: "memory", id: "m1", label: "Runs on Mondays", memoryKind: "experience" }),
      item({ source: "memory", id: "m2", label: "Lives near the canal", memoryKind: "fact" }),
      item({ source: "review", id: "r1", date: "2026-11-18", label: "Likes cold mornings" }),
    ],
  }));
});

describe("CalendarPage", () => {
  it("loads the six-week month range and puts items on their day", async () => {
    renderPage();
    expect(await screen.findByText("Morning run by the canal")).toBeTruthy();
    expect(listCalendarRange).toHaveBeenCalledWith("2026-10-26", "2026-12-06");
    expect(screen.getByRole("heading", { name: /2026/ })).toBeTruthy();
    expect(screen.getByText("Le parc")).toBeTruthy();
    expect(screen.getByText("2 memories")).toBeTruthy();
    expect(screen.getByText("1 to review")).toBeTruthy();
    expect(screen.getByText("Le parc").closest("a")?.getAttribute("href")).toBe("/agent");
  });

  it("hides a source when its box is unticked, and remembers it", async () => {
    renderPage();
    await screen.findByText("Morning run by the canal");
    const panel = screen.getByRole("complementary", { name: "Calendar panel" });
    fireEvent.click(within(panel).getByRole("checkbox", { name: /Memories/ }));
    expect(screen.queryByText("2 memories")).toBeNull();
    expect(JSON.parse(localStorage.getItem("pai.calendar.sources") ?? "{}").memory).toBe(false);
  });

  it("lists items by day in the agenda", async () => {
    renderPage("agenda");
    expect(await screen.findByText("Runs on Mondays")).toBeTruthy();
    expect(listCalendarRange).toHaveBeenCalledWith("2026-11-01", "2026-11-30");
    expect(screen.getByText("4 messages")).toBeTruthy();
    expect(screen.getByText("Experience")).toBeTruthy();
  });

  it("steps and switches views through onNavigate", async () => {
    const { onNavigate } = renderPage();
    await screen.findByText("Morning run by the canal");
    fireEvent.click(screen.getByRole("button", { name: "Next month" }));
    expect(onNavigate).toHaveBeenCalledWith({ date: "2026-12-01" });
    fireEvent.click(screen.getByRole("tab", { name: "Week" }));
    expect(onNavigate).toHaveBeenCalledWith({ view: "week" });
  });
});
