import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useRef, useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import { DictationButton } from "./dictation-button";

let status: { state: string; message?: string } = { state: "not_loaded" };
let heard = "I walked to the market.";
const calls: string[] = [];

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    dictationStatus: async () => status,
    listModels: async () => [
      { id: "v2", role: "speech", active: false, languages: "English" },
      { id: "v3", role: "speech", active: true, languages: "French, English and more" },
    ],
    dictationWarmUp: async () => {
      calls.push("warm_up");
      return null;
    },
    transcribeDictation: async (pcm: string) => {
      calls.push(`transcribe(${pcm.length > 0})`);
      return { text: heard, durationMs: 1000 };
    },
  },
}));

// The microphone is a browser API; a fake recording returns one second of audio.
const cancelled: boolean[] = [];
vi.mock("./dictation", async (orig) => ({
  ...(await orig<typeof import("./dictation")>()),
  startRecording: async () => ({
    stop: async () => new Float32Array(16_000).fill(0.1),
    cancel: () => cancelled.push(true),
  }),
}));

function Harness({ initial = "" }: { initial?: string }) {
  const [draft, setDraft] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  return (
    <>
      <textarea
        aria-label="Journal entry"
        ref={box}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
      />
      <DictationButton box={box} draft={draft} setDraft={setDraft} setError={setError} />
      {error && <p role="alert">{error}</p>}
    </>
  );
}

function renderHarness(initial?: string) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <TooltipProvider>
        <Harness initial={initial} />
      </TooltipProvider>
    </QueryClientProvider>,
  );
}

const draft = () => (screen.getByLabelText("Journal entry") as HTMLTextAreaElement).value;

beforeEach(() => {
  status = { state: "not_loaded" };
  heard = "I walked to the market.";
  calls.length = 0;
  cancelled.length = 0;
});

describe("DictationButton", () => {
  it("records, then writes the transcript into the draft unsaved", async () => {
    renderHarness("This morning");
    fireEvent.click(await screen.findByRole("button", { name: "Dictate" }));
    const stop = await screen.findByRole("button", { name: "Stop dictation" });
    expect(calls).toContain("warm_up");
    fireEvent.click(stop);
    await waitFor(() => expect(draft()).toBe("This morning I walked to the market."));
    expect(calls).toContain("transcribe(true)");
    expect(screen.getByRole("button", { name: "Dictate" })).toBeEnabled();
  });

  it("says which languages the chosen speech model understands", async () => {
    // The tooltip measures itself; jsdom has no ResizeObserver.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    renderHarness();
    fireEvent.focus(await screen.findByRole("button", { name: "Dictate" }));
    expect((await screen.findAllByText(/Dictate \(French, English and more\)/)).length).toBeGreaterThan(0);
  });

  it("inserts at the cursor when the editor has focus", async () => {
    heard = "Rain.";
    renderHarness("Morning. Evening.");
    const box = screen.getByLabelText("Journal entry") as HTMLTextAreaElement;
    box.focus();
    box.setSelectionRange(9, 9);
    fireEvent.click(await screen.findByRole("button", { name: "Dictate" }));
    fireEvent.click(await screen.findByRole("button", { name: "Stop dictation" }));
    await waitFor(() => expect(draft()).toBe("Morning. Rain. Evening."));
  });

  it("Escape cancels a recording and drops the audio", async () => {
    renderHarness();
    fireEvent.click(await screen.findByRole("button", { name: "Dictate" }));
    await screen.findByRole("button", { name: "Stop dictation" });
    fireEvent.keyDown(window, { key: "Escape" });
    await screen.findByRole("button", { name: "Dictate" });
    expect(cancelled).toEqual([true]);
    expect(calls.some((c) => c.startsWith("transcribe"))).toBe(false);
    expect(draft()).toBe("");
  });

  it("says where to get the model when it is not installed", async () => {
    status = { state: "not_installed" };
    renderHarness();
    const mic = await screen.findByRole("button", { name: "Dictate" });
    await waitFor(() => expect(mic.className).toContain("text-foreground/40"));
    fireEvent.click(mic);
    expect(await screen.findByRole("alert")).toHaveTextContent("Settings → Models");
    expect(calls).toEqual([]);
  });

  it("reports silence instead of inserting nothing", async () => {
    heard = "";
    renderHarness("Kept");
    fireEvent.click(await screen.findByRole("button", { name: "Dictate" }));
    fireEvent.click(await screen.findByRole("button", { name: "Stop dictation" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No words were heard");
    expect(draft()).toBe("Kept");
  });
});
