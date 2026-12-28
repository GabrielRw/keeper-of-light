import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { PersonalityMapDto_Serialize, TraitExampleDto } from "@/lib/ipc/bindings";

import { passages } from "./example-picker";
import { MapView } from "./map-view";
import { clearDraft } from "./questionnaire-form";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/today">{children}</a>,
}));

const FACTORS = ["extraversion", "agreeableness", "conscientiousness", "stability", "intellect"] as const;
const ENTRY = "Stayed home tonight. Read until late!\nThen slept.";

let map: PersonalityMapDto_Serialize;
let saved: number[] | null;

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    questionnaireItems: async () =>
      Array.from({ length: 50 }, (_, i) => ({
        text: `Statement ${i + 1}.`,
        factor: FACTORS[i % 5],
        reversed: false,
      })),
    personalityMap: async () => map,
    saveQuestionnaire: async (answers: number[]) => {
      saved = answers;
      map = { ...map, sheet: sheet(answers) };
    },
    deleteQuestionnaire: async () => {
      map = { sheet: null, examples: [] };
    },
    addTraitExample: async (example: TraitExampleDto) => {
      map = { ...map, examples: [...map.examples, { example, localDate: "2026-12-01" }] };
    },
    removeTraitExample: async () => {
      map = { ...map, examples: [] };
    },
    searchLibrary: async () => ({
      hits: [{ entry: { id: "e1", text: ENTRY, localDate: "2026-12-01" }, snippet: [] }],
    }),
  },
}));

const sheet = (answers: number[]) => ({
  answers,
  answeredOn: "2026-12-22",
  scores: FACTORS.map((factor, i) => ({ factor, percent: [20, 55, 80, 50, 100][i] })),
});

function show() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <MapView />
    </QueryClientProvider>,
  );
}

// By label and text here, not by role: role lookups are slow over 50 radios.
const answerPage = (label: string) => {
  for (const radio of screen.getAllByLabelText(label)) fireEvent.click(radio);
};

describe("MapView", () => {
  beforeEach(() => {
    map = { sheet: null, examples: [] };
    saved = null;
    clearDraft();
  });

  it("asks all 50 statements before drawing anything, and keeps the draft", async () => {
    const first = show();
    fireEvent.click(await screen.findByText("Start"));
    await screen.findByText("Statement 1.");
    expect(screen.queryByTestId("band")).toBeNull();
    expect((screen.getByText("Next") as HTMLButtonElement).disabled).toBe(true);
    answerPage("Very accurate");
    fireEvent.click(screen.getByText("Next"));
    first.unmount();

    // Coming back to the tab picks up at the first unanswered page.
    show();
    fireEvent.click(await screen.findByText("Start"));
    await screen.findByText("Statement 11.");
    for (let page = 1; page < 5; page++) {
      answerPage("Very inaccurate");
      if (page < 4) fireEvent.click(screen.getByText("Next"));
    }
    fireEvent.click(screen.getByText("Draw my map"));
    expect(await screen.findAllByTestId("band")).toHaveLength(5);
    expect(saved).toEqual([...Array(10).fill(5), ...Array(40).fill(1)]);
  }, 30_000);

  it("draws each score as a band and shows the answers behind it", async () => {
    map.sheet = sheet(Array(50).fill(4));
    show();
    const bands = await screen.findAllByTestId("band");
    expect([bands[0].style.left, bands[0].style.right]).toEqual(["5%", "65%"]);
    expect([bands[4].style.left, bands[4].style.right]).toEqual(["85%", "0%"]);
    expect(screen.getByText("Your answers lean reserved.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Agreeableness/ }));
    expect(screen.getByText(/sit around the middle, between direct and accommodating/)).toBeTruthy();
    await waitFor(() => expect(screen.getAllByText("Moderately accurate")).toHaveLength(10));
    expect(screen.getByText("Statement 2.")).toBeTruthy();
  });

  it("shows only the passage the owner picks, at the end they pick", async () => {
    map.sheet = sheet(Array(50).fill(3));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Add a passage: reserved" }));
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "home" } });
    fireEvent.click(await screen.findByRole("button", { name: "Read until late!" }));
    const low = await screen.findByRole("region", { name: "Reserved" });
    expect(await within(low).findByText("“Read until late!”")).toBeTruthy();
    expect(map.examples[0].example).toEqual({
      entryId: "e1",
      factor: "extraversion",
      high: false,
      quote: "Read until late!",
    });
    fireEvent.click(within(low).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(within(low).queryByText("“Read until late!”")).toBeNull());
  });

  it("deletes the map only after confirming", async () => {
    map.sheet = sheet(Array(50).fill(3));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    expect(map.sheet).not.toBeNull();
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("button", { name: "Start" })).toBeTruthy();
  });

  it("offers exact pieces of an entry", () => {
    const pieces = passages(ENTRY);
    expect(pieces).toEqual(["Stayed home tonight.", "Read until late!", "Then slept."]);
    for (const p of pieces) expect(ENTRY).toContain(p);
  });
});
