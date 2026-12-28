import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ModelDto } from "@/lib/ipc/bindings";
import { ModelsList } from "./models-card";

const calls: string[] = [];
let models: ModelDto[] = [];

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    listModels: async () => models,
    machineMemory: async () => ({ totalBytes: 24 * 2 ** 30 }),
    setActiveChatModel: async (id: string) => void calls.push(`chat:${id}`),
    setActiveSpeechModel: async (id: string) => {
      calls.push(`speech:${id}`);
      models = models.map((m) => (m.role === "speech" ? { ...m, active: m.id === id } : m));
    },
  },
}));

const model = (over: Partial<ModelDto>): ModelDto => ({
  id: "v2",
  name: "Parakeet v2",
  role: "speech",
  purpose: "Dictation",
  languages: "English",
  licence: "CC-BY-4.0",
  sizeBytes: 660_000_000,
  memoryGb: 1,
  state: "verified",
  active: true,
  partialBytes: null,
  memoryWarning: false,
  ...over,
});

function show() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <ModelsList />
    </QueryClientProvider>,
  );
}

describe("ModelsList", () => {
  beforeEach(() => {
    calls.length = 0;
    models = [
      model({}),
      model({ id: "v3", name: "Parakeet v3", active: false }),
      model({ id: "bge", name: "bge-m3", role: "embedding", languages: null }),
    ];
  });

  it("switches the dictation model without touching the one that answers", async () => {
    show();
    const v3 = await screen.findByTestId("model-v3");
    expect(screen.getByTestId("model-v2-in-use").textContent).toBe("Dictation");
    expect(screen.queryByTestId("model-bge-in-use")).toBeNull();
    fireEvent.click(within(v3).getByText("Use for dictation"));
    await waitFor(() => expect(screen.getByTestId("model-v3-in-use")).toBeTruthy());
    expect(calls).toEqual(["speech:v3"]);
    expect(screen.queryByTestId("model-v2-in-use")).toBeNull();
  });

  it("offers no switch before the download", async () => {
    models = [model({}), model({ id: "v3", name: "Parakeet v3", active: false, state: "missing" })];
    show();
    const v3 = await screen.findByTestId("model-v3");
    expect(within(v3).queryByText("Use for dictation")).toBeNull();
    expect(within(v3).getByText(/Download 0.66 GB/)).toBeTruthy();
  });
});
