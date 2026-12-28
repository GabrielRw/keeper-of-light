import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import type { JournalEntryDto_Serialize } from "@/lib/ipc/bindings";
import { useJournalDay } from "@/lib/ipc/queries";
import { JournalView } from "./journal-view";

// Routing pieces are not under test here.
vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/today">{children}</a>,
}));
vi.mock("./day-navigator", () => ({ DayNavigator: () => null }));

type Shown = { text: string; shownAtMs: number } | null;
type Entry = JournalEntryDto_Serialize;

const OPENING = "What's on your mind right now that you'd like to set down before your day begins?";
const ANOTHER = "What would really matter to you today?";
const FOLLOW_UP = "What made that matter to you?";

/** The fake library behind the mocked IPC commands. */
let store: Entry[] = [];
let isToday = true;
const log: string[] = [];
let failCapture = false;
let followUpOrigin = "model";

function entry(id: string, text: string, extra: Partial<Entry> = {}): Entry {
  return {
    id,
    text,
    createdAtMs: 1_795_010_400_000,
    utcOffsetMinutes: 60,
    localDate: "2026-11-18",
    scope: "private_only",
    author: "user",
    sessionId: null,
    question: null,
    ...extra,
  };
}

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    dictationStatus: async () => ({ state: "not_installed" }),
    listModels: async () => [],
    listJournalDay: async () => ({ date: "2026-11-18", isToday, entries: [...store] }),
    captureJournalEntry: async (text: string) => {
      log.push(`capture_plain(${text})`);
      if (failCapture) throw { kind: "unavailable", message: "volume missing" };
      const e = entry(`p${store.length + 1}`, text);
      store.push(e);
      return e;
    },
    captureGuidedAnswer: async (sessionId: string | null, question: Shown, answer: string) => {
      log.push(`capture_guided(${sessionId},${question?.text ?? "-"},${answer})`);
      const e = entry(`g${store.length + 1}`, answer, { sessionId: "s1", question: question?.text ?? null });
      store.push(e);
      return e;
    },
    guidedQuestion: async (_sessionId: string | null, shown: string[]) => {
      log.push(`question(${shown.length})`);
      return shown.includes(OPENING) ? ANOTHER : OPENING;
    },
    guidedWarmUp: async (voice: string) => {
      log.push(voice === "reflective" ? "warm_up" : `warm_up(${voice})`);
      return true;
    },
    guidedEnd: async () => {
      log.push("end");
      return null;
    },
    guidedPreviewFollowUp: async (
      sessionId: string | null,
      _q: string | null,
      draft: string,
      voice: string,
    ) => {
      log.push(
        voice === "reflective" ? `preview(${sessionId},${draft})` : `preview(${sessionId},${draft},${voice})`,
      );
      return { question: `Ready for « ${draft} »?`, origin: "model", modelId: "qwen" };
    },
    cancelGuidedPreview: async () => {
      log.push("cancel");
      return null;
    },
    guidedFollowUp: async (sessionId: string, voice: string) => {
      log.push(voice === "reflective" ? `follow_up(${sessionId})` : `follow_up(${sessionId},${voice})`);
      return { question: FOLLOW_UP, origin: followUpOrigin, modelId: "qwen" };
    },
    removeGuidedQuestion: async (id: string) => {
      log.push(`remove(${id})`);
      const e = store.find((s) => s.id === id);
      if (e) e.question = null;
      return e;
    },
    changeEntryScope: async () => null,
    forgetJournalEntry: async () => null,
    editJournalEntry: async (id: string, text: string) => {
      log.push(`edit(${id},${text})`);
      const i = store.findIndex((s) => s.id === id);
      // Like the backend: a replacement with a new id, same time and question.
      const e = { ...store[i], id: `${id}-edited`, text };
      store[i] = e;
      return e;
    },
  },
}));

/** The route's data flow: today's entries from the (fake) library. */
function Page({ thinkAheadMs }: { thinkAheadMs: number }) {
  const day = useJournalDay(null);
  return day.data ? <JournalView day={day.data} thinkAheadMs={thinkAheadMs} /> : null;
}

const MODEL_CALLS = ["question", "warm_up", "preview", "follow_up", "capture_guided"];

async function renderJournal({ guided = false, thinkAheadMs = 60_000 } = {}) {
  localStorage.setItem("pai.journal.guided", guided ? "on" : "off");
  localStorage.removeItem("pai.journal.questionVoice");
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  render(
    <QueryClientProvider client={client}>
      <TooltipProvider>
        <Page thinkAheadMs={thinkAheadMs} />
      </TooltipProvider>
    </QueryClientProvider>,
  );
  return (await screen.findByRole("textbox", { name: "Journal entry" })) as HTMLTextAreaElement;
}

beforeEach(() => {
  store = [];
  isToday = true;
  log.length = 0;
  failCapture = false;
  followUpOrigin = "model";
});

describe("JournalView, questions off", () => {
  it("saves on Enter exactly as typed, shows the entry, and never touches the model", async () => {
    const box = await renderJournal();
    expect(box.placeholder).toMatch(/on your mind/);
    fireEvent.change(box, { target: { value: "  Bonjour\nmonde " } });
    fireEvent.keyDown(box, { key: "Enter" });

    await waitFor(() => expect(box.value).toBe(""));
    expect(log).toEqual(["capture_plain(  Bonjour\nmonde )"]);
    const saved = await screen.findByRole("article", { name: "Journal entry" });
    expect(saved).toHaveTextContent("Bonjour");
    expect(log.some((l) => MODEL_CALLS.some((m) => l.startsWith(m)))).toBe(false);
    expect(screen.queryByRole("button", { name: "Another question" })).not.toBeInTheDocument();
  });

  it("Shift+Enter adds a line, and whitespace alone is not saved", async () => {
    const box = await renderJournal();
    fireEvent.change(box, { target: { value: "line one" } });
    fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
    fireEvent.change(box, { target: { value: "   " } });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    expect(log).toEqual([]);
  });

  it("keeps the text when saving fails", async () => {
    failCapture = true;
    const box = await renderJournal();
    fireEvent.change(box, { target: { value: "précieux" } });
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Not saved: volume missing");
    expect(box.value).toBe("précieux");
  });

  it("shows each entry with its scope, its menu, and the app's question apart", async () => {
    store = [
      entry("a", "Le dossier Martin.", { sessionId: "s1", question: "What weighed on you today?" }),
      entry("b", "Plain note", { scope: "professional" }),
    ];
    await renderJournal();
    const answered = screen.getByRole("article", { name: "Answered question" });
    expect(within(answered).getByText("What weighed on you today?")).toBeInTheDocument();
    expect(within(answered).getByText("Question from the app:", { exact: false })).toBeInTheDocument();
    // The default scope gets no badge on saved entries; wider ones do.
    expect(within(answered).queryByText("Private Only")).not.toBeInTheDocument();
    expect(within(answered).getByRole("button", { name: "Entry actions" })).toBeInTheDocument();
    const plain = screen.getByRole("article", { name: "Journal entry" });
    expect(within(plain).getByText("Professional")).toBeInTheDocument();
    // New entries start Private Only.
    expect(
      within(screen.getByRole("region", { name: "Write" })).getByText("Private Only"),
    ).toBeInTheDocument();
  });

  it("removing a saved question keeps the answer", async () => {
    store = [entry("a", "Le dossier Martin.", { sessionId: "s1", question: "What weighed on you today?" })];
    await renderJournal();
    fireEvent.click(screen.getByRole("button", { name: "Remove this question" }));
    await waitFor(() => expect(screen.queryByText("What weighed on you today?")).not.toBeInTheDocument());
    expect(log).toContain("remove(a)");
    expect(screen.getByText("Le dossier Martin.")).toBeInTheDocument();
  });

  it("turning questions on asks one and remembers the choice", async () => {
    await renderJournal();
    fireEvent.click(screen.getByRole("button", { name: "Ask me questions" }));
    await screen.findByText(OPENING);
    expect(log).toEqual(expect.arrayContaining(["question(0)", "warm_up"]));
    expect(localStorage.getItem("pai.journal.guided")).toBe("on");
  });

  it("a past day has no writing area", async () => {
    isToday = false;
    store = [entry("a", "Hier.")];
    localStorage.setItem("pai.journal.guided", "off");
    const client = new QueryClient();
    render(
      <QueryClientProvider client={client}>
        <TooltipProvider>
          <Page thinkAheadMs={60_000} />
        </TooltipProvider>
      </QueryClientProvider>,
    );
    await screen.findByText("Hier.");
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.getByText("Write today")).toBeInTheDocument();
  });
});

describe("JournalView, the thread", () => {
  it("edits an answer in place: Enter saves, and the bubble shows the new text", async () => {
    store = [entry("a", "Le dossier Martn.", { sessionId: "s1", question: "What weighed on you today?" })];
    await renderJournal();
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const box = screen.getByRole("textbox", { name: "Edit entry" });
    fireEvent.change(box, { target: { value: "Le dossier Martin." } });
    fireEvent.keyDown(box, { key: "Enter" });
    await screen.findByText("Le dossier Martin.");
    expect(log).toContain("edit(a,Le dossier Martin.)");
    expect(screen.queryByRole("textbox", { name: "Edit entry" })).not.toBeInTheDocument();
    // The question stays with the edited answer.
    expect(screen.getByRole("article", { name: "Answered question" })).toHaveTextContent(
      "What weighed on you today?",
    );
  });

  it("Escape cancels an edit without saving", async () => {
    store = [entry("a", "Tel quel.")];
    await renderJournal();
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const box = screen.getByRole("textbox", { name: "Edit entry" });
    fireEvent.change(box, { target: { value: "Autre chose" } });
    fireEvent.keyDown(box, { key: "Escape" });
    expect(screen.getByText("Tel quel.")).toBeInTheDocument();
    expect(log.some((l) => l.startsWith("edit"))).toBe(false);
  });

  it("copies an answer's exact text", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    store = [entry("a", "  Mot pour mot\nligne deux ")];
    await renderJournal();
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("  Mot pour mot\nligne deux "));
    await screen.findByRole("button", { name: "Copied" });
  });
});

describe("JournalView, questions on", () => {
  it("saves the answer with its question before asking the follow-up", async () => {
    const box = await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.change(box, { target: { value: "Je me sens dépassé." } });
    fireEvent.keyDown(box, { key: "Enter" });

    await screen.findByText(FOLLOW_UP);
    expect(log.filter((l) => !["warm_up", "end"].includes(l))).toEqual([
      "question(0)",
      `capture_guided(null,${OPENING},Je me sens dépassé.)`,
      "follow_up(s1)",
    ]);
    expect(box.value).toBe("");
    expect(screen.getByRole("article", { name: "Answered question" })).toHaveTextContent(
      "Je me sens dépassé.",
    );

    fireEvent.change(box, { target: { value: "Le travail." } });
    fireEvent.keyDown(box, { key: "Enter", metaKey: true });
    await waitFor(() => expect(log).toContain(`capture_guided(s1,${FOLLOW_UP},Le travail.)`));
  });

  it("removing the pending question saves the answer without one", async () => {
    const box = await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.click(screen.getByRole("button", { name: "Remove this question" }));
    expect(screen.queryByText(OPENING)).not.toBeInTheDocument();
    fireEvent.change(box, { target: { value: "Juste écrire." } });
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    await waitFor(() => expect(log).toContain("capture_guided(null,-,Juste écrire.)"));
  });

  it("plus offers another question without the model", async () => {
    await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.click(screen.getByRole("button", { name: "Another question" }));
    await screen.findByText(ANOTHER);
    expect(log.filter((l) => l.startsWith("question"))).toEqual(["question(0)", "question(1)"]);
    expect(log.some((l) => l.startsWith("follow_up") || l.startsWith("capture"))).toBe(false);
  });

  it("thinks ahead during a typing pause and shows that question at once", async () => {
    const box = await renderJournal({ guided: true, thinkAheadMs: 10 });
    await screen.findByText(OPENING);
    fireEvent.change(box, { target: { value: "Je me sens dépassé." } });
    await waitFor(() => expect(log).toContain("preview(null,Je me sens dépassé.)"));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    await screen.findByText("Ready for « Je me sens dépassé. »?");
    expect(log).not.toContain("follow_up(s1)");
  });

  it("a changed text cancels the preview and asks again on Next", async () => {
    const box = await renderJournal({ guided: true, thinkAheadMs: 10 });
    await screen.findByText(OPENING);
    fireEvent.change(box, { target: { value: "Premier jet" } });
    await waitFor(() => expect(log).toContain("preview(null,Premier jet)"));
    fireEvent.change(box, { target: { value: "Premier jet, corrigé" } });
    expect(log).toContain("cancel");
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    await screen.findByText(FOLLOW_UP);
    expect(log).toContain("follow_up(s1)");
  });

  it("says when the question is built in because no model is available", async () => {
    followUpOrigin = "fallback:no_model";
    const box = await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.change(box, { target: { value: "x" } });
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    await screen.findByText(/local model isn't available/);
  });

  it("asks in the voice chosen in the popup, and remembers it", async () => {
    // jsdom has no ResizeObserver; Radix measures the tooltip the closing dialog refocuses.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    const box = await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.click(screen.getByRole("button", { name: "Question voice: Reflective" }));
    const dialog = await screen.findByRole("dialog", { name: "How should the app ask?" });
    expect(within(dialog).getByRole("radio", { name: /Reflective/ })).toBeChecked();
    expect(within(dialog).getByText("Specialised models")).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("radio", { name: /Decisions/ }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Done" }));

    await waitFor(() => expect(log).toContain("warm_up(decisions)"));
    expect(localStorage.getItem("pai.journal.questionVoice")).toBe("decisions");
    expect(screen.getByRole("button", { name: "Question voice: Decisions" })).toBeInTheDocument();

    fireEvent.change(box, { target: { value: "J'hésite à partir." } });
    fireEvent.keyDown(box, { key: "Enter" });
    await screen.findByText(FOLLOW_UP);
    expect(log).toContain("follow_up(s1,decisions)");
    vi.unstubAllGlobals();
  });

  it("the voice button shows on today even with questions off, without touching the model", async () => {
    await renderJournal();
    expect(screen.getByRole("button", { name: "Question voice: Reflective" })).toBeInTheDocument();
    expect(log.some((l) => l.startsWith("warm_up"))).toBe(false);
  });

  it("turning questions off frees the model and hides the question", async () => {
    await renderJournal({ guided: true });
    await screen.findByText(OPENING);
    fireEvent.click(screen.getByRole("button", { name: "Ask me questions" }));
    await waitFor(() => expect(screen.queryByText(OPENING)).not.toBeInTheDocument());
    expect(log).toContain("end");
    expect(localStorage.getItem("pai.journal.guided")).toBe("off");
  });
});
