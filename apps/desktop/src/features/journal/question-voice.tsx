import { AiSettingIcon, CheckmarkCircle02Icon } from "@hugeicons/core-free-icons";
import { type ReactNode, useCallback, useId, useState } from "react";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { QuestionVoiceDto } from "@/lib/ipc/bindings";
import { cn } from "@/lib/utils";

const KEY = "pai.journal.questionVoice";

type VoiceCard = { id: QuestionVoiceDto; title: string; description: string; art: ReactNode };

/**
 * The voices the app can ask in (ADR 0008, docs/research/2026-11-question-voices.md).
 * Each one only leans the follow-up instructions; the rules (no advice, one
 * open question) are the same for all.
 */
export const VOICES: VoiceCard[] = [
  {
    id: "reflective",
    title: "Reflective",
    description: "The default. Open questions about people, reasons, feelings and plans.",
    art: <Ripples />,
  },
  {
    id: "gentle",
    title: "Gentle",
    description: "Soft and unhurried. Makes room instead of digging.",
    art: <Drift />,
  },
  {
    id: "curious",
    title: "Curious",
    description: "Asks why: the reasons under what you wrote.",
    art: <Spiral />,
  },
  {
    id: "decisions",
    title: "Decisions",
    description: "The reasons, values and trade-offs behind your choices. Never what to choose.",
    art: <Fork />,
  },
  {
    id: "people",
    title: "People",
    description: "The people in your day and what passed between you.",
    art: <Pair />,
  },
  {
    id: "energy",
    title: "Energy",
    description: "What gave you energy, what drained it, what you look forward to.",
    art: <Rise />,
  },
];

function read(): QuestionVoiceDto {
  try {
    const raw = localStorage.getItem(KEY);
    return VOICES.find((v) => v.id === raw)?.id ?? "reflective";
  } catch {
    return "reflective";
  }
}

/** The voice questions are asked in, remembered on this Mac. */
export function useQuestionVoice(): [QuestionVoiceDto, (v: QuestionVoiceDto) => void] {
  const [voice, setVoice] = useState<QuestionVoiceDto>(read);
  const set = useCallback((v: QuestionVoiceDto) => {
    setVoice(v);
    try {
      localStorage.setItem(KEY, v);
    } catch {
      // Storage unavailable: the choice lasts for this visit only.
    }
  }, []);
  return [voice, set];
}

/** The header button and the popup where the owner picks how the app asks. */
export function QuestionVoiceButton({
  voice,
  onChange,
}: {
  voice: QuestionVoiceDto;
  onChange: (v: QuestionVoiceDto) => void;
}) {
  const [open, setOpen] = useState(false);
  const current = VOICES.find((v) => v.id === voice) ?? VOICES[0];
  const name = useId();
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <Tooltip>
        <TooltipTrigger asChild>
          <DialogTrigger
            aria-label={`Question voice: ${current.title}`}
            className="grid size-9 place-items-center rounded-lg text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 data-[state=open]:bg-muted data-[state=open]:text-foreground"
          >
            <Icon icon={AiSettingIcon} strokeWidth={1.5} className="size-[1.3rem]" />
          </DialogTrigger>
        </TooltipTrigger>
        <TooltipContent side="bottom" align="end">
          Question voice: {current.title}
        </TooltipContent>
      </Tooltip>
      <DialogContent className="max-h-[calc(100%-3rem)] gap-6 overflow-y-auto p-6 sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="text-lg">How should the app ask?</DialogTitle>
          <DialogDescription>
            Choose a voice for follow-up questions. It changes what they lean towards, not the rules: one open
            question, no advice. Your answers stay yours either way.
          </DialogDescription>
        </DialogHeader>

        <fieldset className="grid gap-3 sm:grid-cols-3">
          <legend className="sr-only">Voice</legend>
          {VOICES.map((v) => {
            const selected = v.id === voice;
            return (
              <label
                key={v.id}
                className={cn(
                  "relative flex cursor-pointer flex-col gap-3 rounded-2xl bg-muted p-3 pb-4 text-left transition-[background-color,box-shadow] duration-150",
                  "hover:bg-foreground/[0.06] has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring/50",
                  selected && "ring-2 ring-foreground/70 hover:bg-muted",
                )}
              >
                <input
                  type="radio"
                  name={name}
                  value={v.id}
                  checked={selected}
                  onChange={() => onChange(v.id)}
                  aria-describedby={`${name}-${v.id}`}
                  className="sr-only"
                />
                <span
                  aria-hidden
                  className="grid aspect-[4/3] place-items-center overflow-hidden rounded-xl bg-foreground/[0.04] text-foreground"
                >
                  {v.art}
                </span>
                <span className="px-1">
                  <span className="block text-[0.9375rem] font-medium text-foreground">{v.title}</span>
                  <span
                    id={`${name}-${v.id}`}
                    className="mt-0.5 block text-[0.8125rem]/snug text-muted-foreground"
                  >
                    {v.description}
                  </span>
                </span>
                {selected && (
                  <Icon
                    icon={CheckmarkCircle02Icon}
                    strokeWidth={1.5}
                    className="absolute top-5 right-5 size-5 text-foreground"
                  />
                )}
              </label>
            );
          })}
        </fieldset>

        <section
          aria-label="Specialised models"
          className="rounded-2xl border border-dashed border-foreground/15 px-5 py-4"
        >
          <p className="text-[0.9375rem] font-medium text-foreground">
            Specialised models <span className="ml-1 text-xs font-normal text-muted-foreground">Later</span>
          </p>
          <p className="mt-1 text-[0.8125rem]/snug text-muted-foreground">
            Voices are instructions to the same local model for now. Choosing a separate model per voice will
            come only if it proves clearly better in testing.
          </p>
        </section>

        <div className="flex justify-end">
          <DialogClose asChild>
            <Button className="rounded-full px-5">Done</Button>
          </DialogClose>
        </div>
      </DialogContent>
    </Dialog>
  );
}

// ---------- illustrations: simple greyscale shapes, one per voice ----------

const ART = "h-[70%] w-auto";

function Ripples() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none">
      {[34, 26, 18, 10].map((r, i) => (
        <circle key={r} cx={60 - i * 3} cy={45} r={r} fill="currentColor" opacity={0.06 + i * 0.05} />
      ))}
    </svg>
  );
}

function Drift() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none">
      {[0, 1, 2, 3].map((i) => (
        <path
          key={i}
          d={`M14 ${34 + i * 9} C 40 ${22 + i * 9}, 64 ${48 + i * 9}, 106 ${32 + i * 9}`}
          stroke="currentColor"
          strokeWidth={5}
          strokeLinecap="round"
          opacity={0.1 + i * 0.07}
        />
      ))}
    </svg>
  );
}

function Spiral() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none">
      <path
        d="M60 45 m0 -4 a4 4 0 1 1 -4 4 a9 9 0 1 1 9 9 a15 15 0 1 1 -15 -15 a22 22 0 1 1 22 22 a30 30 0 1 1 -30 -30"
        stroke="currentColor"
        strokeWidth={4}
        strokeLinecap="round"
        opacity={0.3}
      />
      <circle cx={60} cy={45} r={4} fill="currentColor" opacity={0.45} />
    </svg>
  );
}

function Fork() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none" strokeLinecap="round">
      <path d="M18 45 H52" stroke="currentColor" strokeWidth={6} opacity={0.35} />
      <path d="M52 45 C 70 45, 76 22, 102 22" stroke="currentColor" strokeWidth={6} opacity={0.22} />
      <path d="M52 45 C 70 45, 76 68, 102 68" stroke="currentColor" strokeWidth={6} opacity={0.14} />
      <circle cx={52} cy={45} r={7} fill="currentColor" opacity={0.45} />
    </svg>
  );
}

function Pair() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none">
      <circle cx={46} cy={45} r={26} fill="currentColor" opacity={0.12} />
      <circle cx={74} cy={45} r={26} fill="currentColor" opacity={0.18} />
      <circle cx={46} cy={45} r={6} fill="currentColor" opacity={0.3} />
      <circle cx={74} cy={45} r={6} fill="currentColor" opacity={0.4} />
    </svg>
  );
}

function Rise() {
  return (
    <svg aria-hidden="true" viewBox="0 0 120 90" className={ART} fill="none">
      {[40, 30, 20].map((r, i) => (
        <path
          key={r}
          d={`M${60 - r} 72 a${r} ${r} 0 0 1 ${r * 2} 0`}
          fill="currentColor"
          opacity={0.08 + i * 0.08}
        />
      ))}
      <path d="M14 72 H106" stroke="currentColor" strokeWidth={3} strokeLinecap="round" opacity={0.25} />
    </svg>
  );
}
