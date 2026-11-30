import { Link } from "@tanstack/react-router";
import { Fragment } from "react";

/** Where each `[n]` citation points. */
export type CitationTarget = { number: number; entryId: string; localDate: string };
/** A confirmed memory the answer may cite as `[Mn]`. */
export type MemoryCitation = { number: number; statement: string };

const CITATION = /(\[\s*M?\d+(?:\s*,\s*M?\d+)*\s*\])/g;
const CHIP =
  "mx-0.5 inline-flex h-4 min-w-4 items-center justify-center rounded px-1 align-super text-[10px] font-medium text-foreground no-underline hover:bg-accent";

/**
 * The answer's text with `[n]` / `[1, 2]` citations turned into small links
 * that open the cited journal entry, and `[M1]` into links to the memory.
 * Unknown numbers stay plain text.
 */
export function AnswerText({
  text,
  citations,
  memories = [],
}: {
  text: string;
  citations: CitationTarget[];
  memories?: MemoryCitation[];
}) {
  const byNumber = new Map(citations.map((c) => [c.number, c]));
  const memoryByNumber = new Map(memories.map((m) => [m.number, m]));
  const parts = text.split(CITATION);
  return (
    <p className="whitespace-pre-wrap break-words">
      {parts.map((part, i) => {
        const refs = part.match(/^\[([M\d,\s]+)\]$/)?.[1];
        if (!refs) {
          // biome-ignore lint/suspicious/noArrayIndexKey: text parts have no identity beyond their position.
          return <Fragment key={i}>{part}</Fragment>;
        }
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: as above.
          <Fragment key={i}>
            {refs
              .split(",")
              .map((r) => r.trim())
              .map((ref) => {
                if (ref.startsWith("M")) {
                  const memory = memoryByNumber.get(Number(ref.slice(1)));
                  return memory ? (
                    <Link
                      key={ref}
                      to="/library"
                      search={{ tab: "memories" }}
                      className={`${CHIP} bg-primary/10`}
                      title={memory.statement}
                      aria-label={`Memory ${ref.slice(1)}: ${memory.statement}`}
                    >
                      {ref}
                    </Link>
                  ) : (
                    <span key={ref}>[{ref}]</span>
                  );
                }
                const n = Number(ref);
                const target = byNumber.get(n);
                return target ? (
                  <Link
                    key={ref}
                    to="/today"
                    search={{ date: target.localDate, entry: target.entryId }}
                    className={`${CHIP} bg-muted`}
                    aria-label={`Source ${n}`}
                  >
                    {n}
                  </Link>
                ) : (
                  <span key={ref}>[{ref}]</span>
                );
              })}
          </Fragment>
        );
      })}
    </p>
  );
}
