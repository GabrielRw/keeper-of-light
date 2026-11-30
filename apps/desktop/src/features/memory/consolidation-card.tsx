import { Refresh01Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card, CardAction, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Spinner } from "@/components/ui/spinner";
import { useConsolidateNow, useConsolidationStatus } from "@/lib/ipc/queries";

/** Reading the journal for memories: what is left, what happened last. */
export function ConsolidationCard() {
  const status = useConsolidationStatus();
  const run = useConsolidateNow();
  const s = status.data;

  let line: string;
  if (status.isError) line = status.error.message;
  else if (!s) line = "…";
  else if (!s.available) line = "Memories need the chat model (Settings → Models).";
  else if (s.running && s.pausedForGuided)
    line = `Paused while you use the guided journal. ${s.pendingEntries} ${plural(s.pendingEntries, "entry", "entries")} left.`;
  else if (s.running)
    line = `Reading your journal… ${s.pendingEntries} ${plural(s.pendingEntries, "entry", "entries")} left.`;
  else if (s.pendingEntries > 0)
    line = `${s.pendingEntries} ${plural(s.pendingEntries, "entry", "entries")} not read yet.`;
  else line = "Every entry has been read.";

  const last = s?.lastRun;
  return (
    <Card size="sm">
      <CardHeader>
        <CardTitle className="flex items-center gap-2 text-sm">
          {s?.running && !s.pausedForGuided && <Spinner className="size-3.5" />}
          Memory proposals
        </CardTitle>
        <CardDescription>
          {line}
          {last && !s?.running && (
            <>
              {" "}
              Last run: {last.entriesProcessed} read, {last.candidatesProposed} proposed
              {last.proposalsDropped > 0 &&
                `, ${last.proposalsDropped} discarded (quote not found or already known)`}
              .
            </>
          )}
          {s?.lastError && !s.running && (
            <span className="block text-destructive">Stopped: {s.lastError}</span>
          )}
          {s && s.failedEntries > 0 && (
            <span className="block">
              {s.failedEntries} {plural(s.failedEntries, "entry", "entries")} could not be read after 3 tries.
            </span>
          )}
        </CardDescription>
        <CardAction>
          <Button
            size="sm"
            variant="outline"
            disabled={!s?.available || (s.running && !s.pausedForGuided) || run.isPending}
            onClick={() => run.mutate(undefined, { onError: (e) => toast.error(e.message) })}
          >
            <Icon icon={Refresh01Icon} /> Read now
          </Button>
        </CardAction>
      </CardHeader>
    </Card>
  );
}

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);
