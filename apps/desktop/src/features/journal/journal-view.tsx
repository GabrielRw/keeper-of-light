import { Link } from "@tanstack/react-router";
import { Add01Icon, ArrowUp02Icon, BulbIcon, Call02Icon, NoteEditIcon } from "@hugeicons/core-free-icons";
import { HeaderActions } from "@/components/header-actions";
import { Icon, type IconSvgElement } from "@/components/icon";
import { useCallback, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Spinner } from "@/components/ui/spinner";
import { Textarea } from "@/components/ui/textarea";
import { Toggle } from "@/components/ui/toggle";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import type { FollowUpDto_Serialize, JournalDayDto, QuestionVoiceDto } from "@/lib/ipc/bindings";
import {
  endGuided,
  useCaptureGuidedAnswer,
  useCaptureJournalEntry,
  useGuidedFollowUp,
  useGuidedQuestion,
  useRemoveGuidedQuestion,
  useThinkAhead,
  warmUpGuided,
} from "@/lib/ipc/queries";
import { DayNavigator } from "./day-navigator";
import { DictationButton } from "./dictation-button";
import { AppQuestion, EntryBlock, ScopeBadge } from "./entry-block";
import { QuestionVoiceButton, useQuestionVoice } from "./question-voice";

/** The question on screen. `text: null` once the user removed it. */
type Pending = { text: string | null; shownAtMs: number; note?: string };

const NO_MODEL_NOTE = "The local model isn't available, so this is a built-in question.";
const GUIDED_KEY = "pai.journal.guided";

/** Whether the app asks questions. A per-Mac convenience, off by default. */
function useGuidedSetting(): [boolean, (on: boolean) => void] {
  const [on, setOn] = useState(() => {
    try {
      return localStorage.getItem(GUIDED_KEY) === "on";
    } catch {
      return false;
    }
  });
  const set = useCallback((value: boolean) => {
    setOn(value);
    try {
      localStorage.setItem(GUIDED_KEY, value ? "on" : "off");
    } catch {
      // Storage unavailable: the choice lasts for this visit only.
    }
  }, []);
  return [on, set];
}

/** "Good evening." and the opening prompt, by the hour on this Mac. */
function greetingFor(hour: number): { greeting: string; prompt: string } {
  if (hour >= 5 && hour < 12)
    return {
      greeting: "Good morning.",
      prompt: "What's on your mind right now that you'd like to set down before your day begins?",
    };
  if (hour >= 12 && hour < 18)
    return {
      greeting: "Good afternoon.",
      prompt: "How is the day going so far? Set down whatever is on your mind.",
    };
  return {
    greeting: "Good evening.",
    prompt: "What's on your mind tonight that you'd like to set down before the day ends?",
  };
}

/**
 * The journal (ADR 0008), as a calm thread. An empty today opens on a
 * greeting and one card to write in. Once there is writing (or a question),
 * the day reads as a conversation: the app's questions as plain text on the
 * left, the user's words in bubbles on the right, and the card docks at the
 * bottom. With questions on, Next saves and asks a follow-up; off, it only
 * saves.
 */
export function JournalView({
  day,
  focusId,
  thinkAheadMs = 1200,
}: {
  day: JournalDayDto;
  /** An entry to scroll to and highlight (opened from search). */
  focusId?: string;
  /** Typing pause after which the follow-up is prepared ("async thinking"). */
  thinkAheadMs?: number;
}) {
  const remove = useRemoveGuidedQuestion();
  const [guided, setGuided] = useGuidedSetting();
  const [voice, setVoice] = useQuestionVoice();
  const [error, setError] = useState<string | null>(null);
  const removeQuestion = (id: string) =>
    remove.mutate(id, { onError: (e) => setError(`Question not removed: ${e.message}`) });
  const w = useWriter({ guided, voice, thinkAheadMs, setError });

  // Opened from search: bring the entry into view once it is rendered.
  useEffect(() => {
    if (focusId) document.getElementById(`entry-${focusId}`)?.scrollIntoView?.({ block: "center" });
  }, [focusId]);

  // Writing today: keep the newest line of the thread in view.
  const endRef = useRef<HTMLDivElement>(null);
  const count = day.entries.length;
  const tail = `${count}|${w.pending?.text ?? ""}|${w.thinking}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll whenever the thread grows.
  useEffect(() => {
    if (day.isToday && !focusId) endRef.current?.scrollIntoView?.({ block: "end" });
  }, [tail]);

  const asking = guided && (!!w.pending?.text || w.thinking || w.question.isPending);
  const empty = day.isToday && count === 0 && !asking;
  const { greeting, prompt } = greetingFor(new Date().getHours());

  return (
    <div className="flex h-full flex-col">
      <HeaderActions>
        <DayNavigator date={day.date} isToday={day.isToday} />
        {day.isToday && <QuestionVoiceButton voice={voice} onChange={setVoice} />}
        {day.isToday && <QuestionsToggle on={guided} onChange={setGuided} />}
      </HeaderActions>

      {empty ? (
        <div className="flex min-h-0 flex-[1_1_0] flex-col items-center justify-end px-6 pb-7">
          <h1 className="animate-in fade-in slide-in-from-bottom-1 pr-[0.1em] text-center font-script text-[clamp(3.25rem,6.2vw,5rem)] leading-[1.15] text-foreground duration-700 ease-out motion-reduce:animate-none">
            {greeting}
          </h1>
        </div>
      ) : (
        <ScrollArea className="min-h-0 flex-[1_1_0]">
          <div className={cn(THREAD, "flex flex-col gap-6 pt-8 pb-10")}>
            {day.entries.map((entry) => (
              <EntryBlock
                key={entry.id}
                entry={entry}
                highlighted={entry.id === focusId}
                onRemoveQuestion={removeQuestion}
              />
            ))}
            {day.isToday && guided && <ThreadTail w={w} />}
            {!day.isToday && count === 0 && (
              <div className="flex flex-col items-center gap-3 py-24 text-center">
                <Icon
                  icon={NoteEditIcon}
                  strokeWidth={1.5}
                  className="size-7 text-muted-foreground"
                  aria-hidden
                />
                <p className="text-muted-foreground">Nothing was written this day.</p>
              </div>
            )}
            <div ref={endRef} />
          </div>
        </ScrollArea>
      )}

      {day.isToday ? (
        <div className="flex shrink-0 justify-center px-6 pb-6">
          <Composer w={w} guided={guided} docked={!empty} prompt={prompt} error={error} setError={setError} />
        </div>
      ) : (
        <div className="flex shrink-0 items-center justify-center gap-4 border-t px-6 py-3 text-sm text-muted-foreground">
          <span>Entries are saved on the day you write them.</span>
          <Button asChild variant="outline" size="sm" className="rounded-full">
            <Link to="/today" search={{}}>
              Write today
            </Link>
          </Button>
        </div>
      )}

      {/* An empty day sits the greeting and card a little above centre; it
          collapses as the thread starts, so the card glides down to dock. */}
      <div
        aria-hidden
        className={cn(
          "shrink-0 transition-[flex-grow] duration-700 ease-[cubic-bezier(0.16,1,0.3,1)] motion-reduce:transition-none",
          empty ? "flex-[2.2_1_0]" : "flex-[0_1_0]",
        )}
      />
    </div>
  );
}

/**
 * The thread's column: exactly the writer's box (49rem inside the same 1.5rem
 * gutter), so questions start at its left edge and answers end at its right.
 */
const THREAD = "mx-auto w-full max-w-[52rem] px-6";

/** The lightbulb in the header: whether the app asks questions. */
function QuestionsToggle({ on, onChange }: { on: boolean; onChange: (on: boolean) => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Toggle
          pressed={on}
          onPressedChange={onChange}
          aria-label="Ask me questions"
          className="size-9 rounded-lg text-muted-foreground hover:text-foreground data-[state=on]:bg-question/10 data-[state=on]:text-question [&_svg:not([class*='size-'])]:size-[1.3rem]"
        >
          <Icon icon={BulbIcon} strokeWidth={1.5} />
        </Toggle>
      </TooltipTrigger>
      <TooltipContent side="bottom" align="end" className="max-w-64">
        {on
          ? "Questions on: the app asks one, and a follow-up after each answer (local model)."
          : "Questions off: just write. No questions, and the model is not used."}
      </TooltipContent>
    </Tooltip>
  );
}

/** A card button for something planned but not built yet. */
function SoonButton({ icon, label }: { icon: IconSvgElement; label: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-disabled="true"
          aria-label={`${label} (coming soon)`}
          className="grid size-8 cursor-default place-items-center rounded-full text-foreground/70 outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
        >
          <Icon icon={icon} strokeWidth={1.5} className="size-[1.15rem]" />
        </button>
      </TooltipTrigger>
      <TooltipContent>{label} is coming soon</TooltipContent>
    </Tooltip>
  );
}

/** Today's writing state: the guided sitting, the current question, the draft, Next. */
function useWriter({
  guided,
  voice,
  thinkAheadMs,
  setError,
}: {
  guided: boolean;
  /** The voice follow-ups are asked in (a per-Mac preference). */
  voice: QuestionVoiceDto;
  thinkAheadMs: number;
  setError: (e: string | null) => void;
}) {
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [shown, setShown] = useState<string[]>([]);
  const [draft, setDraft] = useState("");
  const question = useGuidedQuestion();
  const captureGuided = useCaptureGuidedAnswer();
  const capturePlain = useCaptureJournalEntry();
  const followUp = useGuidedFollowUp();
  const thinkAhead = useThinkAhead(thinkAheadMs);
  const [awaitingAhead, setAwaitingAhead] = useState(false);
  const boxRef = useRef<HTMLTextAreaElement>(null);
  /** Whether this guided stretch has asked its opening question yet. */
  const opened = useRef(false);

  const show = (text: string, note?: string) => {
    setPending({ text, shownAtMs: Date.now(), note });
    setShown((s) => [...s, text]);
  };

  const ask = (session: string | null, already: string[]) =>
    question.mutate(
      { sessionId: session, shown: already },
      {
        onSuccess: (q) => show(q),
        onError: (e) => setError(`No question available: ${e.message}. You can still write.`),
      },
    );

  // Questions on: an opening question, once per stretch (StrictMode runs
  // effects twice in development). Off: no question, no model.
  // biome-ignore lint/correctness/useExhaustiveDependencies: reacts to the setting only.
  useEffect(() => {
    if (!guided) {
      opened.current = false;
      setPending(null);
      return;
    }
    if (opened.current) return;
    opened.current = true;
    ask(sessionId, shown);
  }, [guided]);

  // Questions on: load the model and keep memory extraction off it; turning
  // questions off or leaving frees it. Paired so StrictMode's remount ends held.
  useEffect(() => {
    if (!guided) return;
    return endGuided;
  }, [guided]);

  // Cache the instructions in the chosen voice (again whenever it changes).
  useEffect(() => {
    if (guided) warmUpGuided(voice);
  }, [guided, voice]);

  // Think ahead while the user writes (questions on only).
  useEffect(() => {
    if (guided) thinkAhead.update(sessionId, pending?.text ?? null, draft, voice);
    else thinkAhead.stop();
  }, [guided, thinkAhead, sessionId, pending?.text, draft, voice]);

  // A new question: put the cursor in the card to answer it.
  useEffect(() => {
    if (pending) boxRef.current?.focus();
  }, [pending]);

  const thinking = followUp.isPending || awaitingAhead;
  const saving = captureGuided.isPending || capturePlain.isPending;
  const busy = saving || thinking || question.isPending;
  const hasText = draft.trim().length > 0;

  /** Questions on: save the answer first; `then` runs only once it is stored. */
  const saveAnswer = (then: (session: string) => void) => {
    captureGuided.mutate(
      {
        sessionId,
        question: pending?.text ? { text: pending.text, shownAtMs: pending.shownAtMs } : null,
        answer: draft,
      },
      {
        onSuccess: (entry) => {
          const session = entry.sessionId ?? sessionId;
          setDraft("");
          setPending(null);
          if (session) {
            setSessionId(session);
            then(session);
          }
        },
        onError: (e) => setError(`Not saved: ${e.message}. Your text is still here.`),
      },
    );
  };

  const showFollowUp = (f: FollowUpDto_Serialize) =>
    show(f.question, f.origin === "fallback:no_model" ? NO_MODEL_NOTE : undefined);

  const next = () => {
    if (!hasText || busy) return;
    setError(null);
    if (!guided) {
      // Keep the draft until the save succeeds, so nothing is lost on error.
      capturePlain.mutate(draft, {
        onSuccess: () => setDraft(""),
        onError: (e) => setError(`Not saved: ${e.message}. Your text is still here.`),
      });
      return;
    }
    // Prepared while the user was writing, for exactly this text?
    const ready = thinkAhead.take(sessionId, pending?.text ?? null, draft, voice);
    if (ready) setAwaitingAhead(true);
    saveAnswer(async (session) => {
      const prepared = ready ? await ready : null;
      setAwaitingAhead(false);
      if (prepared) return showFollowUp(prepared);
      followUp.mutate(
        { sessionId: session, voice },
        {
          onSuccess: showFollowUp,
          onError: (e) => setError(`No follow-up question: ${e.message}. Your answer is saved.`),
        },
      );
    });
  };

  const another = () => {
    if (busy) return;
    setError(null);
    thinkAhead.stop();
    if (hasText) saveAnswer((session) => ask(session, shown));
    else ask(sessionId, shown);
  };

  return {
    pending,
    setPending,
    draft,
    setDraft,
    boxRef,
    question,
    thinking,
    saving,
    busy,
    hasText,
    next,
    another,
  };
}

type Writer = ReturnType<typeof useWriter>;

/** The end of today's thread: the question waiting for an answer, or the app thinking. */
function ThreadTail({ w }: { w: Writer }) {
  if (w.thinking || (w.question.isPending && !w.pending))
    return (
      <p role="status" className="flex items-center gap-2 text-[0.9375rem] text-muted-foreground">
        <Spinner /> {w.thinking ? "Reading what you wrote…" : "Finding a question…"}
      </p>
    );
  const pending = w.pending;
  if (!pending?.text) return null;
  return (
    <AppQuestion
      text={pending.text}
      onRemove={() => w.setPending({ ...pending, text: null, note: undefined })}
    >
      {pending.note && <p className="text-xs text-muted-foreground">{pending.note}</p>}
    </AppQuestion>
  );
}

/** Today's writing card: text, dictation, call (soon), Next, and its tray. */
function Composer({
  w,
  guided,
  docked,
  prompt,
  error,
  setError,
}: {
  w: Writer;
  guided: boolean;
  /** Docked at the bottom under the day's thread, or alone on an empty day. */
  docked: boolean;
  /** The opening prompt shown in an empty card. */
  prompt: string;
  error: string | null;
  setError: (e: string | null) => void;
}) {
  const placeholder = !docked
    ? prompt
    : w.pending?.text
      ? "Answer, or write anything…"
      : "What else is on your mind?";

  return (
    <section className="flex w-full max-w-[49rem] flex-col gap-4" aria-label="Write">
      <div>
        <div className="relative z-10 rounded-[1.125rem] border border-foreground/15 bg-background shadow-[0_1px_2px_oklch(0_0_0/0.03),0_12px_32px_-18px_oklch(0_0_0/0.18)] transition-[border-color,box-shadow] duration-200 focus-within:border-foreground/25 focus-within:shadow-[0_1px_2px_oklch(0_0_0/0.04),0_16px_40px_-18px_oklch(0_0_0/0.22)]">
          <Textarea
            ref={w.boxRef}
            value={w.draft}
            onChange={(e) => {
              w.setDraft(e.target.value);
              if (error) setError(null);
            }}
            onKeyDown={(e) => {
              // Enter saves (⌘↩ too); Shift+Enter adds a line.
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                w.next();
              }
            }}
            placeholder={placeholder}
            aria-label="Journal entry"
            className={cn(
              "max-h-[40vh] resize-none rounded-none border-0 bg-transparent px-6 pt-5 pb-1 text-[1.0625rem]/relaxed shadow-none placeholder:text-muted-foreground/80 focus-visible:ring-0 md:text-[1.0625rem] dark:bg-transparent",
              docked ? "min-h-14" : "min-h-24",
            )}
          />
          <div className="flex items-center justify-end gap-1 px-3 pb-3">
            <SoonButton icon={Call02Icon} label="Talking it through" />
            <DictationButton
              box={w.boxRef}
              draft={w.draft}
              setDraft={w.setDraft}
              setError={setError}
              disabled={w.saving}
            />
            <Tooltip>
              <TooltipTrigger asChild>
                {/* span: disabled buttons don't fire hover events */}
                <span
                  className={cn(
                    "overflow-hidden transition-[width,opacity,margin] duration-200 ease-out",
                    w.hasText || w.saving || w.thinking ? "ml-1 w-8 opacity-100" : "w-0 opacity-0",
                  )}
                >
                  <Button
                    type="button"
                    onClick={w.next}
                    disabled={!w.hasText || w.busy}
                    aria-label="Next"
                    className="size-8 rounded-full p-0 disabled:opacity-60"
                  >
                    {w.saving || w.thinking ? <Spinner /> : <Icon icon={ArrowUp02Icon} strokeWidth={2} />}
                  </Button>
                </span>
              </TooltipTrigger>
              <TooltipContent>{guided ? "Save and get a follow-up question (↩)" : "Save (↩)"}</TooltipContent>
            </Tooltip>
          </div>
        </div>
        <div className="-mt-4 flex min-h-12 items-center gap-2 rounded-b-[1.125rem] border border-t-0 border-foreground/8 bg-tray px-4 pt-5 pb-2 text-xs text-muted-foreground">
          <ScopeBadge scope="private_only" />
          {guided && (
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={w.another}
                  disabled={w.busy}
                  className="h-6 gap-1 rounded-full px-2 text-xs text-muted-foreground hover:text-foreground"
                  aria-label="Another question"
                >
                  <Icon icon={Add01Icon} strokeWidth={1.5} className="size-3.5" />
                  Another question
                </Button>
              </TooltipTrigger>
              <TooltipContent>
                {w.hasText ? "Save and ask something else" : "Ask something else"}
              </TooltipContent>
            </Tooltip>
          )}
          <span className="ml-auto hidden text-muted-foreground/80 sm:inline">
            <kbd className="font-sans">↩</kbd> to save · <kbd className="font-sans">⇧↩</kbd> new line
          </span>
        </div>
      </div>
      {error && (
        <p role="alert" className="px-1 text-sm text-destructive">
          {error}
        </p>
      )}
    </section>
  );
}
