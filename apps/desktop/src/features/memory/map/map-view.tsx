import { Link } from "@tanstack/react-router";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { cn } from "cn";
import type {
  AnswerSheetDto,
  PersonalityMapDto_Serialize,
  ShownExampleDto,
  TraitScoreDto,
} from "@/lib/ipc/bindings";
import {
  useDeleteQuestionnaire,
  usePersonalityMap,
  useQuestionnaireItems,
  useRemoveTraitExample,
} from "@/lib/ipc/queries";

import { shortDay } from "./day";
import { ExamplePicker } from "./example-picker";
import { ANSWERS, BAND, bandSentence, leanLabel, leanSentence, side, TRAITS } from "./map-copy";
import { clearDraft, QuestionnaireForm } from "./questionnaire-form";

/**
 * The owner's Big Five, from their own answers to the IPIP-50 questionnaire
 * (ADR 0021). Entries are never read for traits: the passages beside a trait
 * are the ones the owner chose, and they change nothing.
 */
export function MapView() {
  const map = usePersonalityMap();
  const [answering, setAnswering] = useState(false);

  if (map.isError) return <p className="text-sm text-destructive">{map.error.message}</p>;
  if (!map.data) return null;
  const { sheet, examples } = map.data;

  if (answering) {
    return (
      <div className="flex flex-col gap-4">
        <h2 className="text-2xl font-semibold tracking-tight">Questionnaire</h2>
        <QuestionnaireForm onDone={() => setAnswering(false)} onCancel={() => setAnswering(false)} />
      </div>
    );
  }
  if (!sheet) return <Start onStart={() => setAnswering(true)} />;
  return <Drawn sheet={sheet} examples={examples} onAgain={() => setAnswering(true)} />;
}

function Start({ onStart }: { onStart: () => void }) {
  return (
    <Card>
      <CardContent className="flex flex-col items-start gap-4 py-4">
        <h2 className="text-2xl font-semibold tracking-tight">A map of you</h2>
        <p className="max-w-prose leading-relaxed text-muted-foreground">
          Answer 50 short statements about yourself, and the map shows where your answers fall on the Big
          Five. It takes about 10 minutes. The map is drawn from your answers only: the assistant doesn't read
          your entries to guess at them.
        </p>
        <p className="max-w-prose text-xs text-muted-foreground">
          Your answers stay in your encrypted library and are not used in the assistant's replies. The
          statements are the public-domain IPIP Big Five markers (ipip.ori.org).
        </p>
        <Button onClick={onStart}>Start</Button>
      </CardContent>
    </Card>
  );
}

function Drawn({
  sheet,
  examples,
  onAgain,
}: {
  sheet: AnswerSheetDto;
  examples: PersonalityMapDto_Serialize["examples"];
  onAgain: () => void;
}) {
  const [selected, setSelected] = useState(0);
  const [deleting, setDeleting] = useState(false);
  const score = sheet.scores[selected];

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight">A map of you</h2>
          <p className="text-muted-foreground">From your answers on {shortDay(sheet.answeredOn)}</p>
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={onAgain}>
            Answer again
          </Button>
          <Button variant="ghost" onClick={() => setDeleting(true)}>
            Delete
          </Button>
        </div>
      </header>

      <Card>
        <CardHeader className="flex flex-wrap items-center justify-between gap-3">
          <CardTitle className="text-lg">Big Five</CardTitle>
          <span className="flex items-center gap-2 text-xs text-muted-foreground">
            <span className="h-2.5 w-7 rounded-full bg-orange-300 dark:bg-orange-800" />
            Your answers, give or take {BAND}
          </span>
        </CardHeader>
        <CardContent className="flex flex-col">
          {sheet.scores.map((s, i) => (
            <TraitRow key={s.factor} score={s} selected={i === selected} onSelect={() => setSelected(i)} />
          ))}
        </CardContent>
      </Card>

      <div className="grid items-start gap-6 md:grid-cols-2">
        <Card>
          <CardContent className="flex flex-col gap-4">
            <p className="text-sm font-medium text-muted-foreground">{TRAITS[score.factor].name}</p>
            <h3 className="text-xl leading-snug font-semibold">
              {leanSentence(score.factor, score.percent)}
            </h3>
            <p className="leading-relaxed text-muted-foreground">
              {bandSentence(score.factor, score.percent)}
            </p>
            <OwnAnswers sheet={sheet} score={score} />
          </CardContent>
        </Card>
        <Examples
          key={score.factor}
          score={score}
          examples={examples.filter((e) => e.example.factor === score.factor)}
        />
      </div>

      {deleting && <DeleteDialog onClose={() => setDeleting(false)} />}
    </div>
  );
}

function TraitRow({
  score,
  selected,
  onSelect,
}: {
  score: TraitScoreDto;
  selected: boolean;
  onSelect: () => void;
}) {
  const trait = TRAITS[score.factor];
  return (
    <button
      type="button"
      onClick={onSelect}
      aria-pressed={selected}
      className={cn(
        "grid grid-cols-[minmax(0,170px)_minmax(0,1fr)] items-center gap-x-5 gap-y-2 rounded-lg border-t px-3 py-3 text-left first:border-t-0 hover:bg-muted/60 focus-visible:outline-2 focus-visible:outline-blue-600 sm:grid-cols-[minmax(0,170px)_minmax(0,1fr)_160px]",
        selected && "bg-blue-50 hover:bg-blue-50 dark:bg-blue-950/40",
      )}
    >
      <span className="font-medium">{trait.name}</span>
      <span className="flex flex-col gap-1.5">
        <span className="relative h-3 overflow-hidden rounded-full bg-muted">
          <span
            data-testid="band"
            className="absolute inset-y-0 rounded-full bg-orange-300 dark:bg-orange-800"
            style={{
              left: `${Math.max(0, score.percent - BAND)}%`,
              right: `${Math.max(0, 100 - score.percent - BAND)}%`,
            }}
          />
          <span className="absolute inset-y-0 left-1/2 w-px bg-foreground/40" />
        </span>
        <span className="flex justify-between text-xs text-muted-foreground">
          <span>{trait.low}</span>
          <span>{trait.high}</span>
        </span>
      </span>
      <span
        className={cn(
          "justify-self-start rounded-full px-2.5 py-1 text-xs font-medium sm:justify-self-end",
          side(score.percent) === "middle"
            ? "bg-muted text-muted-foreground"
            : "bg-orange-100 text-orange-950 dark:bg-orange-950 dark:text-orange-100",
        )}
      >
        {leanLabel(score.factor, score.percent)}
      </span>
    </button>
  );
}

/** The ten answers behind one band, so nothing in it is hidden. */
function OwnAnswers({ sheet, score }: { sheet: AnswerSheetDto; score: TraitScoreDto }) {
  const items = useQuestionnaireItems();
  const own = (items.data ?? [])
    .map((item, i) => ({ item, answer: sheet.answers[i] }))
    .filter(({ item }) => item.factor === score.factor);
  return (
    <details>
      <summary className="cursor-pointer font-medium">What you answered</summary>
      <ul className="mt-2 flex flex-col divide-y text-sm">
        {own.map(({ item, answer }) => (
          <li key={item.text} className="flex justify-between gap-4 py-1.5">
            <span>{item.text}</span>
            <span className="shrink-0 text-muted-foreground">{ANSWERS[answer - 1]}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

function Examples({ score, examples }: { score: TraitScoreDto; examples: ShownExampleDto[] }) {
  const [adding, setAdding] = useState<"low" | "high" | null>(null);
  const remove = useRemoveTraitExample();
  const trait = TRAITS[score.factor];
  return (
    <Card>
      <CardHeader>
        <CardTitle>From your journal</CardTitle>
        <p className="text-sm text-muted-foreground">
          Passages you choose, to picture each end in your own words. They don't change the map.
        </p>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        {(["low", "high"] as const).map((end) => (
          <section key={end} aria-label={trait[end]} className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <h4 className="font-medium">{trait[end]}</h4>
              <Button
                size="sm"
                variant="outline"
                aria-label={`Add a passage: ${trait[end].toLowerCase()}`}
                onClick={() => setAdding(end)}
              >
                Add
              </Button>
            </div>
            {examples
              .filter((e) => e.example.high === (end === "high"))
              .map((e) => (
                <figure
                  key={`${e.example.entryId}-${e.example.quote}`}
                  className="rounded-lg bg-muted px-3 py-2.5"
                >
                  <blockquote>“{e.example.quote}”</blockquote>
                  <figcaption className="mt-1 flex items-center justify-between gap-2 text-xs text-muted-foreground">
                    <Link
                      to="/today"
                      search={{ date: e.localDate, entry: e.example.entryId }}
                      className="hover:underline"
                    >
                      {shortDay(e.localDate)}
                    </Link>
                    <button
                      type="button"
                      className="hover:underline"
                      disabled={remove.isPending}
                      onClick={() => remove.mutate(e.example)}
                    >
                      Remove
                    </button>
                  </figcaption>
                </figure>
              ))}
          </section>
        ))}
        {remove.isError && (
          <p role="alert" className="text-sm text-destructive">
            {remove.error.message}
          </p>
        )}
      </CardContent>
      {adding && (
        <ExamplePicker factor={score.factor} high={adding === "high"} onClose={() => setAdding(null)} />
      )}
    </Card>
  );
}

function DeleteDialog({ onClose }: { onClose: () => void }) {
  const del = useDeleteQuestionnaire();
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Delete your map?</DialogTitle>
          <DialogDescription>
            This permanently erases your 50 answers and the passages you chose. Your journal entries stay.
          </DialogDescription>
        </DialogHeader>
        {del.isError && (
          <p role="alert" className="text-sm text-destructive">
            {del.error.message}
          </p>
        )}
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Keep it
          </Button>
          <Button
            variant="destructive"
            disabled={del.isPending}
            onClick={() =>
              del.mutate(undefined, {
                onSuccess: () => {
                  clearDraft();
                  onClose();
                },
              })
            }
          >
            Delete
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
