import { useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { cn } from "cn";
import { useQuestionnaireItems, useSaveQuestionnaire } from "@/lib/ipc/queries";

import { ANSWERS } from "./map-copy";

const PER_PAGE = 10;

/**
 * Answers not saved yet: kept in memory only, so that changing tab doesn't
 * lose them and nothing personal is written outside the encrypted library.
 */
let draft: Record<number, number> = {};

export function clearDraft() {
  draft = {};
}

/** The 50 statements, ten at a time. */
export function QuestionnaireForm({ onDone, onCancel }: { onDone: () => void; onCancel?: () => void }) {
  const items = useQuestionnaireItems();
  const save = useSaveQuestionnaire();
  const [answers, setAnswers] = useState(draft);
  const [page, setPage] = useState(() => {
    const first = Array.from({ length: 50 }, (_, i) => i).find((i) => !draft[i]);
    return Math.floor((first ?? 49) / PER_PAGE);
  });
  const top = useRef<HTMLDivElement>(null);

  if (items.isError) return <p className="text-sm text-destructive">{items.error.message}</p>;
  if (!items.data) return null;

  const total = items.data.length;
  const start = page * PER_PAGE;
  const shown = items.data.slice(start, start + PER_PAGE);
  const pageDone = shown.every((_, i) => answers[start + i]);
  const last = start + PER_PAGE >= total;
  const count = Object.keys(answers).length;

  const answer = (i: number, value: number) => {
    draft = { ...draft, [i]: value };
    setAnswers(draft);
  };
  const go = (to: number) => {
    setPage(to);
    top.current?.scrollIntoView?.({ block: "start" });
    top.current?.focus({ preventScroll: true });
  };
  const finish = () =>
    save.mutate(
      items.data.map((_, i) => answers[i]),
      {
        onSuccess: () => {
          clearDraft();
          onDone();
        },
      },
    );

  return (
    <div ref={top} tabIndex={-1} className="flex scroll-mt-4 flex-col gap-4 outline-none">
      <div className="flex flex-col gap-2">
        <p className="text-muted-foreground">
          How accurately does each statement describe you, as you generally are now, not as you wish to be?
          Think of yourself beside people you know of the same sex and roughly your age.
        </p>
        <div className="flex items-center gap-3">
          <Progress value={(count / total) * 100} aria-label="Statements answered" className="flex-1" />
          <span className="text-xs text-muted-foreground tabular-nums">
            {count} of {total}
          </span>
        </div>
      </div>

      <Card>
        <CardContent className="flex flex-col divide-y">
          {shown.map((item, i) => {
            const n = start + i;
            return (
              <fieldset key={item.text} className="flex flex-col gap-2 py-4 first:pt-0 last:pb-0">
                <legend className="float-left font-medium">{item.text}</legend>
                <div className="clear-both grid grid-cols-5 gap-1.5">
                  {ANSWERS.map((label, a) => (
                    <label
                      key={label}
                      className={cn(
                        "flex min-h-11 cursor-pointer items-center justify-center rounded-md border px-1.5 py-1 text-center text-xs text-muted-foreground hover:bg-muted has-focus-visible:outline-2 has-focus-visible:outline-blue-600",
                        answers[n] === a + 1 &&
                          "border-orange-500 bg-orange-100 font-medium text-orange-950 hover:bg-orange-100 dark:bg-orange-950 dark:text-orange-100",
                      )}
                    >
                      <input
                        type="radio"
                        name={`statement-${n}`}
                        className="sr-only"
                        checked={answers[n] === a + 1}
                        onChange={() => answer(n, a + 1)}
                      />
                      {label}
                    </label>
                  ))}
                </div>
              </fieldset>
            );
          })}
        </CardContent>
      </Card>

      {save.isError && (
        <p role="alert" className="text-sm text-destructive">
          {save.error.message}
        </p>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex gap-2">
          {page > 0 && (
            <Button variant="outline" onClick={() => go(page - 1)}>
              Back
            </Button>
          )}
          {onCancel && (
            <Button variant="ghost" onClick={onCancel}>
              Cancel
            </Button>
          )}
        </div>
        <div className="flex items-center gap-3">
          {!pageDone && (
            <span className="text-xs text-muted-foreground">Answer every statement to go on.</span>
          )}
          {last ? (
            <Button disabled={count < total || save.isPending} onClick={finish}>
              Draw my map
            </Button>
          ) : (
            <Button disabled={!pageDone} onClick={() => go(page + 1)}>
              Next
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
