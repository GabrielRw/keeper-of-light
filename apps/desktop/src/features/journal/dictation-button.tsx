import { Mic01Icon, StopIcon } from "@hugeicons/core-free-icons";
import { type RefObject, useEffect, useRef, useState } from "react";

import { Icon } from "@/components/icon";
import { Spinner } from "@/components/ui/spinner";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import {
  useDictationLanguages,
  useDictationStatus,
  useTranscribeDictation,
  warmUpDictation,
} from "@/lib/ipc/queries";
import { cn } from "@/lib/utils";
import { insertDictation, MAX_DICTATION_MS, pcm16Base64, type Recording, startRecording } from "./dictation";

type Phase = { kind: "idle" } | { kind: "recording"; startedAt: number } | { kind: "transcribing" };

const NOT_INSTALLED = "Dictation needs the speech model. Download Parakeet in Settings → Models.";

function clock(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/**
 * The card's mic (ADR 0013): press to record, press again to stop. The local
 * model writes what was said into the draft (at the cursor if the editor had
 * focus, else at the end), unsaved, so it can
 * be edited before Next. Escape cancels a recording. Audio is never stored.
 */
export function DictationButton({
  box,
  draft,
  setDraft,
  setError,
  disabled,
}: {
  box: RefObject<HTMLTextAreaElement | null>;
  draft: string;
  setDraft: (text: string) => void;
  setError: (e: string | null) => void;
  disabled?: boolean;
}) {
  const status = useDictationStatus();
  const languages = useDictationLanguages();
  const transcribe = useTranscribeDictation();
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [now, setNow] = useState(0);
  const recording = useRef<Recording | null>(null);
  /** The editor had focus when recording began: insert at its cursor, else append. */
  const atCursor = useRef(false);
  // Latest draft for the async insert (the person may type while it transcribes).
  const latest = useRef(draft);
  latest.current = draft;

  const notInstalled = status.data?.state === "not_installed";
  const unavailable = status.data?.state === "unavailable" ? status.data.message : null;

  const insert = (text: string) => {
    const el = box.current;
    const current = latest.current;
    const start = atCursor.current && el ? el.selectionStart : current.length;
    const end = atCursor.current && el ? el.selectionEnd : current.length;
    const { value, caret } = insertDictation(current, start, end, text);
    setDraft(value);
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(caret, caret);
    });
  };

  const stop = async () => {
    const rec = recording.current;
    recording.current = null;
    if (!rec) return;
    setPhase({ kind: "transcribing" });
    const samples = await rec.stop();
    transcribe.mutate(pcm16Base64(samples), {
      onSuccess: (d) => {
        if (d.text) insert(d.text);
        else setError("No words were heard. Try again a little closer to the mic.");
      },
      onError: (e) => setError(`Dictation failed: ${e.message}. Your text is unchanged.`),
      onSettled: () => setPhase({ kind: "idle" }),
    });
  };

  const start = async () => {
    setError(null);
    if (notInstalled) return setError(NOT_INSTALLED);
    atCursor.current = document.activeElement === box.current;
    try {
      recording.current = await startRecording();
    } catch (e) {
      const denied = e instanceof DOMException && e.name === "NotAllowedError";
      return setError(
        denied
          ? "Microphone access is off. Allow Keeper of Light AI in System Settings → Privacy & Security → Microphone."
          : `The microphone could not start: ${e instanceof Error ? e.message : String(e)}`,
      );
    }
    warmUpDictation();
    const startedAt = Date.now();
    setNow(startedAt);
    setPhase({ kind: "recording", startedAt });
  };

  const cancel = () => {
    recording.current?.cancel();
    recording.current = null;
    setPhase({ kind: "idle" });
  };

  // While recording: tick the clock, stop at the limit, Escape cancels.
  // biome-ignore lint/correctness/useExhaustiveDependencies: tied to the recording only.
  useEffect(() => {
    if (phase.kind !== "recording") return;
    const timer = setInterval(() => {
      const t = Date.now();
      setNow(t);
      if (t - phase.startedAt >= MAX_DICTATION_MS) void stop();
    }, 250);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") cancel();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      clearInterval(timer);
      window.removeEventListener("keydown", onKey);
    };
  }, [phase]);

  // Leaving the page mid-recording releases the mic and drops the audio.
  useEffect(() => () => recording.current?.cancel(), []);

  const isRecording = phase.kind === "recording";
  const busy = phase.kind === "transcribing";
  const label = isRecording ? "Stop dictation" : "Dictate";
  const hint = isRecording
    ? "Stop and write it in (Esc cancels)"
    : notInstalled
      ? NOT_INSTALLED
      : unavailable
        ? `Dictation is unavailable: ${unavailable}`
        : `Dictate${languages ? ` (${languages})` : ""}. Transcribed on this Mac; audio is not kept.`;

  return (
    <div className="flex items-center gap-1">
      {isRecording && (
        <span
          role="status"
          className="flex items-center gap-1.5 pr-1 text-xs tabular-nums text-muted-foreground"
        >
          <span
            aria-hidden
            className="size-2 animate-pulse rounded-full bg-destructive motion-reduce:animate-none"
          />
          {clock(now - phase.startedAt)}
        </span>
      )}
      {busy && (
        <span role="status" className="pr-1 text-xs text-muted-foreground">
          Transcribing…
        </span>
      )}
      <Tooltip>
        <TooltipTrigger asChild>
          <button
            type="button"
            onClick={() => (isRecording ? void stop() : void start())}
            disabled={busy || (disabled && !isRecording)}
            aria-label={label}
            aria-pressed={isRecording}
            className={cn(
              "grid size-8 place-items-center rounded-full outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring/50 disabled:opacity-60",
              isRecording
                ? "bg-destructive/10 text-destructive hover:bg-destructive/15"
                : "text-foreground/70 hover:bg-foreground/5 hover:text-foreground",
              (notInstalled || unavailable) && !isRecording && "text-foreground/40",
            )}
          >
            {busy ? (
              <Spinner />
            ) : (
              <Icon icon={isRecording ? StopIcon : Mic01Icon} strokeWidth={1.5} className="size-[1.15rem]" />
            )}
          </button>
        </TooltipTrigger>
        <TooltipContent className="max-w-64">{hint}</TooltipContent>
      </Tooltip>
    </div>
  );
}
