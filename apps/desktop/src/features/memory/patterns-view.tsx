import { Link } from "@tanstack/react-router";

import { Card, CardContent, CardHeader } from "@/components/ui/card";
import type { AssumptionDto, CheckedEntryDto, DeclaredDto, LivedPatternDto } from "@/lib/ipc/bindings";
import { useMemoryPatterns, usePremiseAssumptions } from "@/lib/ipc/queries";

/** "3 March 2026", for a range of days. */
function shortDay(isoDate: string): string {
  const [y, m, d] = isoDate.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString(undefined, {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
}

function DayLink({ date }: { date: string }) {
  return (
    <Link to="/today" search={{ date }} className="hover:underline">
      {shortDay(date)}
    </Link>
  );
}

/**
 * What the owner did next to how they wrote it felt, and, apart, what they
 * have said matters: built by fixed rules from approved memories, no model
 * reads it and it names no motive. Then what their questions took for
 * granted, as the assistant checked it after each answer. Nothing here is
 * used in answers.
 */
export function PatternsView() {
  const patterns = useMemoryPatterns();
  const assumptions = usePremiseAssumptions();
  if (patterns.isError) return <p className="text-sm text-destructive">{patterns.error.message}</p>;
  if (!patterns.data) return null;
  const { lived, declared } = patterns.data;

  return (
    <div className="flex flex-col gap-6">
      <p className="text-xs text-muted-foreground">
        The first two parts are put together from your approved memories by fixed rules, not by the assistant.
        Nothing here is used in answers.
      </p>
      <section className="flex flex-col gap-3" aria-labelledby="patterns-lived">
        <div>
          <h2 id="patterns-lived" className="text-sm font-medium">
            What you did, and how it felt
          </h2>
          <p className="text-xs text-muted-foreground">
            Entries where you wrote about doing something and how it felt, grouped by activity.
          </p>
        </div>
        {lived.length === 0 && (
          <p className="py-4 text-center text-sm text-muted-foreground">
            Nothing yet. This fills in as you approve memories of what you did and how it felt.
          </p>
        )}
        {lived.map((p) => (
          <LivedCard key={`${p.activity}-${p.first}`} pattern={p} />
        ))}
      </section>
      <section className="flex flex-col gap-3" aria-labelledby="patterns-declared">
        <div>
          <h2 id="patterns-declared" className="text-sm font-medium">
            What you have said matters
          </h2>
          <p className="text-xs text-muted-foreground">
            Values and opinions you wrote down, kept apart from what you did.
          </p>
        </div>
        {declared.length === 0 && (
          <p className="py-4 text-center text-sm text-muted-foreground">Nothing yet.</p>
        )}
        {declared.map((d) => (
          <DeclaredCard key={d.id} declared={d} />
        ))}
      </section>
      <section className="flex flex-col gap-3" aria-labelledby="patterns-assumed">
        <div>
          <h2 id="patterns-assumed" className="text-sm font-medium">
            What your questions took for granted
          </h2>
          <p className="text-xs text-muted-foreground">
            After an answer, the assistant reads what your question assumed about you and checks it against
            the entries the answer was given. It can be wrong: the entries are what count.
          </p>
        </div>
        {assumptions.isError && <p className="text-sm text-destructive">{assumptions.error.message}</p>}
        {assumptions.data?.length === 0 && (
          <p className="py-4 text-center text-sm text-muted-foreground">
            Nothing yet. This fills in when you ask a question that takes something about you for granted.
          </p>
        )}
        {assumptions.data?.map((a) => (
          <AssumptionCard key={a.answerId} assumption={a} />
        ))}
      </section>
    </div>
  );
}

function LivedCard({ pattern }: { pattern: LivedPatternDto }) {
  const entries = pattern.days === 1 ? "1 day" : `${pattern.days} days`;
  return (
    <Card size="sm">
      <CardHeader>
        <p className="text-sm font-medium">{pattern.activity}</p>
        <p className="text-xs text-muted-foreground">
          {entries}
          {pattern.first === pattern.last ? (
            <>
              , <DayLink date={pattern.first} />
            </>
          ) : (
            <>
              {" "}
              between <DayLink date={pattern.first} /> and <DayLink date={pattern.last} />
            </>
          )}
        </p>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {pattern.moments.map((m) => (
          <figure key={`${m.localDate}-${m.activityQuote}-${m.reportQuote}`} className="flex flex-col gap-1">
            <blockquote className="border-l-2 pl-3 text-sm text-muted-foreground italic">
              “{m.activityQuote}” … “{m.reportQuote}”
            </blockquote>
            <figcaption className="pl-3 text-xs text-muted-foreground">
              <DayLink date={m.localDate} />
            </figcaption>
          </figure>
        ))}
      </CardContent>
    </Card>
  );
}

function DeclaredCard({ declared }: { declared: DeclaredDto }) {
  return (
    <Card size="sm">
      <CardHeader>
        <p className="text-sm font-medium">{declared.statement}</p>
      </CardHeader>
      <CardContent className="flex flex-col gap-2">
        {declared.evidence.map((e) => (
          <figure key={`${e.localDate}-${e.quote}`} className="flex flex-col gap-1">
            <blockquote className="border-l-2 pl-3 text-sm text-muted-foreground italic">
              “{e.quote}”
            </blockquote>
            <figcaption className="pl-3 text-xs text-muted-foreground">
              <DayLink date={e.localDate} />
            </figcaption>
          </figure>
        ))}
      </CardContent>
    </Card>
  );
}

function CheckedEntries({ label, entries }: { label: string; entries: CheckedEntryDto[] }) {
  if (entries.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs font-medium text-muted-foreground">{label}</p>
      {entries.map((e) => (
        <figure key={e.entryId} className="flex flex-col gap-1">
          <blockquote className="border-l-2 pl-3 text-sm text-muted-foreground">{e.excerpt}</blockquote>
          <figcaption className="pl-3 text-xs text-muted-foreground">
            <DayLink date={e.localDate} />
          </figcaption>
        </figure>
      ))}
    </div>
  );
}

/**
 * The check's verdict is kept but not shown: with only the entries search
 * found for the question, it called the premise borne out where it wasn't in
 * 7 of 36 cases (evals/premise-check-v1/RESULTS.md).
 */
function AssumptionCard({ assumption }: { assumption: AssumptionDto }) {
  return (
    <Card size="sm">
      <CardHeader>
        <p className="text-sm font-medium">
          <Link to="/agent" search={{ c: assumption.conversationId }} className="hover:underline">
            “{assumption.question}”
          </Link>
        </p>
        <p className="text-xs text-muted-foreground">
          Asked <DayLink date={assumption.askedOn} />. Assumed: {assumption.claim}
        </p>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <CheckedEntries label="For" entries={assumption.supporting} />
        <CheckedEntries label="Against" entries={assumption.opposing} />
      </CardContent>
    </Card>
  );
}
