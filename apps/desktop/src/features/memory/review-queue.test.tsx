import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { CandidateDto_Serialize, MemoryDto_Serialize, RelationDto, ScopeDto } from "@/lib/ipc/bindings";

import { ReviewQueue } from "./review-queue";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/today">{children}</a>,
}));
vi.mock("sonner", () => ({ toast: { success: () => {}, error: () => {} } }));

let candidates: CandidateDto_Serialize[] = [];
const approved: [string, RelationDto, ScopeDto | null][] = [];

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    listMemoryCandidates: async () => candidates,
    approveMemoryCandidate: async (
      id: string,
      _edited: string | null,
      relation: RelationDto,
      scope: ScopeDto | null,
    ) => {
      approved.push([id, relation, scope]);
      candidates = [];
      return "m9";
    },
    rejectMemoryCandidate: async () => null,
  },
}));

function candidate(similarTo: MemoryDto_Serialize | null = null): CandidateDto_Serialize {
  return {
    id: "c1",
    kind: "preference",
    statement: "Can't stand crowded restaurants.",
    evidence: { quote: "packed, a bit annoying", localDate: "2026-12-08", writtenAtMs: 1_796_600_000_000 },
    similarTo,
    doubted: false,
  };
}

function show() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <ReviewQueue />
    </QueryClientProvider>,
  );
}

describe("ReviewQueue asks how often a memory is true", () => {
  beforeEach(() => {
    candidates = [candidate()];
    approved.length = 0;
  });

  it("approves only once a scope is chosen, and sends it", async () => {
    show();
    const approve = await screen.findByRole("button", { name: "Approve" });
    expect(approve).toBeDisabled();
    fireEvent.click(screen.getByRole("radio", { name: "Always" }));
    expect(screen.getByText(/shows this once so far/)).toBeInTheDocument();
    fireEvent.click(approve);
    await waitFor(() => expect(approved).toEqual([["c1", { type: "new" }, "all"]]));
  });

  it("says nothing about evidence for a one-off", async () => {
    show();
    fireEvent.click(await screen.findByRole("radio", { name: "Once" }));
    expect(screen.queryByText(/shows this once so far/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await waitFor(() => expect(approved).toEqual([["c1", { type: "new" }, "particular"]]));
  });

  it("does not ask when the proposal is the same as an existing memory", async () => {
    candidates = [
      candidate({
        id: "m1",
        kind: "preference",
        statement: "Dislikes loud bars.",
        asOf: "2026-11-01",
        approvedAtMs: 1_796_000_000_000,
        evidence: [],
        supersededBy: null,
        needsReview: false,
        scope: "most",
      }),
    ];
    show();
    const approve = await screen.findByRole("button", { name: "Approve" });
    expect(screen.queryByText("How often is this true?")).toBeNull();
    fireEvent.click(approve);
    await waitFor(() => expect(approved).toEqual([["c1", { type: "same_as", memoryId: "m1" }, null]]));
  });
});
