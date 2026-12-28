import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { FactorDto, TraitExampleDto } from "@/lib/ipc/bindings";
import { useAddTraitExample, useSearch } from "@/lib/ipc/queries";

import { shortDay } from "./day";
import { TRAITS } from "./map-copy";

/** The backend's limit for one passage. */
const MAX_QUOTE_CHARS = 400;

/** Sentences of an entry, each an exact piece of it. */
export function passages(text: string): string[] {
  return text
    .split(/(?<=[.!?…])\s+|\n+/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0 && [...s].length <= MAX_QUOTE_CHARS);
}

/** The owner searches their entries and picks the sentence to show. */
export function ExamplePicker({
  factor,
  high,
  onClose,
}: {
  factor: FactorDto;
  high: boolean;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState("");
  useEffect(() => {
    const t = setTimeout(() => setAsked(query), 250);
    return () => clearTimeout(t);
  }, [query]);
  const search = useSearch(asked);
  const add = useAddTraitExample();
  const end = TRAITS[factor][high ? "high" : "low"].toLowerCase();
  const looking = asked.trim().length >= 2;
  const hits = looking ? (search.data?.hits ?? []) : [];
  const pick = (example: TraitExampleDto) => add.mutate(example, { onSuccess: onClose });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Add a passage: {end}</DialogTitle>
          <DialogDescription>
            Search your entries, then choose the sentence to show. It does not change the map.
          </DialogDescription>
        </DialogHeader>
        <Input
          autoFocus
          type="search"
          aria-label="Search your entries"
          placeholder="Words or a topic, like “dinner with friends”"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {(add.isError || search.isError) && (
          <p role="alert" className="text-sm text-destructive">
            {(add.error ?? search.error)?.message}
          </p>
        )}
        <div className="-mx-1 flex min-h-0 flex-col gap-4 overflow-y-auto px-1">
          {looking && search.isSuccess && hits.length === 0 && (
            <p className="py-4 text-center text-sm text-muted-foreground">No entries found.</p>
          )}
          {hits.map(({ entry }) => (
            <section key={entry.id} aria-label={shortDay(entry.localDate)} className="flex flex-col gap-1">
              <h3 className="text-xs text-muted-foreground">{shortDay(entry.localDate)}</h3>
              {[...new Set(passages(entry.text))].map((quote) => (
                <Button
                  key={quote}
                  variant="ghost"
                  disabled={add.isPending}
                  className="h-auto justify-start px-2 py-1.5 text-left font-normal whitespace-normal"
                  onClick={() => pick({ entryId: entry.id, factor, high, quote })}
                >
                  {quote}
                </Button>
              ))}
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
