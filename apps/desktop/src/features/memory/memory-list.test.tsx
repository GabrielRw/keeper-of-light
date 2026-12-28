import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { MemoryDto_Serialize } from "@/lib/ipc/bindings";

import { MemoryList } from "./memory-list";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/today">{children}</a>,
}));

let store: MemoryDto_Serialize[] = [];
const confirmed: [string, string | null][] = [];

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    listMemories: async () => store.map((m) => ({ ...m })),
    confirmMemory: async (id: string, statement: string | null) => {
      confirmed.push([id, statement]);
      const m = store.find((s) => s.id === id);
      if (!m) throw { kind: "not_found", message: "gone" };
      Object.assign(m, { needsReview: false, statement: statement ?? m.statement });
      return m;
    },
    forgetMemory: async () => null,
  },
}));

function memory(extra: Partial<MemoryDto_Serialize> = {}): MemoryDto_Serialize {
  return {
    id: "m1",
    kind: "decision",
    statement: "Paints at the studio on Tuesdays.",
    asOf: "2026-12-01",
    approvedAtMs: 1_796_000_000_000,
    evidence: [{ quote: "Studio again tonight.", localDate: "2026-12-08", writtenAtMs: 1_796_600_000_000 }],
    supersededBy: null,
    needsReview: true,
    scope: null,
    ...extra,
  };
}

function show() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <MemoryList />
    </QueryClientProvider>,
  );
}

describe("MemoryList review of a memory whose entry changed", () => {
  beforeEach(() => {
    store = [memory()];
    confirmed.length = 0;
  });

  it("asks to check the wording and keeps it rewritten", async () => {
    show();
    const box = await screen.findByRole("textbox", { name: "Memory wording" });
    expect(screen.getByText(/isn’t used in answers until you check it/)).toBeInTheDocument();
    fireEvent.change(box, { target: { value: "Paints at the studio." } });
    fireEvent.click(screen.getByRole("button", { name: "Keep with this wording" }));
    await waitFor(() => expect(confirmed).toEqual([["m1", "Paints at the studio."]]));
    await waitFor(() => expect(screen.queryByRole("textbox", { name: "Memory wording" })).toBeNull());
  });

  it("keeps the wording unchanged when nothing was edited", async () => {
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Keep" }));
    await waitFor(() => expect(confirmed).toEqual([["m1", null]]));
  });

  it("shows no review for a memory that needs none", async () => {
    store = [memory({ needsReview: false })];
    show();
    await screen.findByText("Paints at the studio on Tuesdays.");
    expect(screen.queryByRole("textbox", { name: "Memory wording" })).toBeNull();
  });
});
