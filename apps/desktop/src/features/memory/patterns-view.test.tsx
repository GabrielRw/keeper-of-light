import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { AssumptionDto, MemoryPatternsDto } from "@/lib/ipc/bindings";

import { PatternsView } from "./patterns-view";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/today">{children}</a>,
}));

let patterns: MemoryPatternsDto = { lived: [], declared: [] };
let assumptions: AssumptionDto[] = [];

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    memoryPatterns: async () => patterns,
    premiseAssumptions: async () => assumptions,
  },
}));

function show() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <PatternsView />
    </QueryClientProvider>,
  );
}

describe("PatternsView", () => {
  beforeEach(() => {
    patterns = { lived: [], declared: [] };
    assumptions = [];
  });

  it("says nothing is there yet when no memory pairs up", async () => {
    show();
    expect(await screen.findByText(/This fills in as you approve memories/)).toBeTruthy();
    expect(screen.getByText(/Nothing here is used in answers/)).toBeTruthy();
  });

  it("shows what was done with how it felt, and what was said to matter apart", async () => {
    patterns = {
      lived: [
        {
          activity: "Repairs bikes at the workshop.",
          days: 2,
          first: "2026-03-03",
          last: "2026-05-20",
          moments: [
            {
              localDate: "2026-03-03",
              activityQuote: "Workshop this morning",
              reportQuote: "lost track of time",
            },
            { localDate: "2026-05-20", activityQuote: "Workshop again", reportQuote: "hours flew by" },
          ],
        },
      ],
      declared: [
        {
          id: "c9",
          kind: "value",
          statement: "Family comes first.",
          evidence: [{ localDate: "2026-04-01", quote: "family comes first, I always say it" }],
        },
      ],
    };
    show();
    expect(await screen.findByText("Repairs bikes at the workshop.")).toBeTruthy();
    expect(screen.getByText(/2 days/)).toBeTruthy();
    expect(screen.getByText(/“Workshop again” … “hours flew by”/)).toBeTruthy();
    expect(screen.getByText("Family comes first.")).toBeTruthy();
    expect(screen.getByText(/family comes first, I always say it/)).toBeTruthy();
  });

  it("shows what a question took for granted, with the entries for and against", async () => {
    assumptions = [
      {
        answerId: "a1",
        conversationId: "c1",
        question: "I've always loved running, right?",
        askedOn: "2026-11-20",
        claim: "They have always loved running.",
        supporting: [{ entryId: "e1", localDate: "2026-03-02", excerpt: "Ran 10k, felt great." }],
        opposing: [{ entryId: "e2", localDate: "2026-10-01", excerpt: "Skipped the run, relieved." }],
      },
    ];
    show();
    expect(await screen.findByText(/I've always loved running, right\?/)).toBeTruthy();
    expect(screen.getByText(/Assumed: They have always loved running\./)).toBeTruthy();
    // The check's verdict is not shown.
    expect(screen.queryByText(/against it\./)).toBeNull();
    expect(screen.getByText("Ran 10k, felt great.")).toBeTruthy();
    expect(screen.getByText("Skipped the run, relieved.")).toBeTruthy();
  });
});
