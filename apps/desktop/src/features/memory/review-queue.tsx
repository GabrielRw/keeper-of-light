import { Link } from "@tanstack/react-router";
import { Tick02Icon, PencilEdit02Icon, Alert02Icon, Cancel01Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader } from "@/components/ui/card";
import { Textarea } from "@/components/ui/textarea";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { formatDay } from "@/features/journal/dates";
import type { MemoryEvidenceDto, RelationDto, ScopeDto } from "@/lib/ipc/bindings";
import {
  type MemoryCandidate,
  useApproveCandidate,
  useMemoryCandidates,
  useRejectCandidate,
} from "@/lib/ipc/queries";

import { KindBadge } from "./kind-badge";

/** Proposed memories, one card each. Nothing is remembered until approved. */
export function ReviewQueue() {
  const candidates = useMemoryCandidates();
  if (candidates.isError) return <p className="text-sm text-destructive">{candidates.error.message}</p>;
  if (!candidates.data) return null;
  if (candidates.data.length === 0)
    return (
      <p className="py-8 text-center text-sm text-muted-foreground">
        Nothing to review. New proposals appear here after your journal is read.
      </p>
    );
  return (
    <div className="flex flex-col gap-3">
      <p className="text-xs text-muted-foreground">
        Approve what is true and worth remembering. Rejected proposals are not suggested again.
      </p>
      {candidates.data.map((c) => (
        <CandidateCard key={c.id} candidate={c} />
      ))}
    </div>
  );
}

type Choice = "new" | "same_as" | "updates";

/** How often a memory is true, as the owner chooses it (ADR 0019 phase 2). */
const SCOPES: { value: ScopeDto; label: string }[] = [
  { value: "particular", label: "Once" },
  { value: "some", label: "Sometimes" },
  { value: "most", label: "Usually" },
  { value: "all", label: "Always" },
];

function CandidateCard({ candidate }: { candidate: MemoryCandidate }) {
  const approve = useApproveCandidate();
  const reject = useRejectCandidate();
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(candidate.statement);
  const similar = candidate.similarTo;
  const [choice, setChoice] = useState<Choice>(similar ? "same_as" : "new");
  const [scope, setScope] = useState<ScopeDto | null>(null);
  // "Same thing" adds evidence to a memory that already has its scope.
  const asksScope = !similar || choice !== "same_as";
  const busy = approve.isPending || reject.isPending;

  const onApprove = () => {
    const edited = text.trim() !== candidate.statement ? text.trim() : null;
    const relation: RelationDto =
      similar && choice !== "new" ? { type: choice, memoryId: similar.id } : { type: "new" };
    approve.mutate(
      { id: candidate.id, edited, relation, scope: asksScope ? scope : null },
      {
        onSuccess: () => toast.success("Remembered"),
        onError: (e) => toast.error(e.message),
      },
    );
  };

  return (
    <Card size="sm" aria-label={candidate.doubted ? "Proposed memory (doubted)" : "Proposed memory"}>
      <CardHeader className="flex flex-row items-start justify-between gap-3">
        {editing ? (
          <Textarea
            value={text}
            onChange={(e) => setText(e.target.value)}
            maxLength={300}
            aria-label="Memory statement"
            autoFocus
          />
        ) : (
          <p className="text-sm font-medium">{text}</p>
        )}
        <KindBadge kind={candidate.kind} />
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {candidate.doubted && (
          <p className="flex items-start gap-1.5 text-xs text-muted-foreground">
            <Icon icon={Alert02Icon} className="mt-0.5 size-3.5 shrink-0" aria-hidden />
            <span>
              A second check doubts this one. It may describe someone else, or change what you wrote. Compare
              it with the passage before approving.
            </span>
          </p>
        )}
        <Evidence evidence={candidate.evidence} />
        {similar && (
          <div className="flex flex-col gap-2 rounded-lg bg-muted/50 p-3 text-xs">
            <p className="text-muted-foreground">
              Looks like a memory you already have ({formatDay(similar.asOf)}):
            </p>
            <p className="text-sm">{similar.statement}</p>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={choice}
              onValueChange={(v) => v && setChoice(v as Choice)}
              aria-label="How this proposal relates to it"
            >
              <ToggleGroupItem value="same_as">Same thing</ToggleGroupItem>
              <ToggleGroupItem value="updates">It changed</ToggleGroupItem>
              <ToggleGroupItem value="new">Unrelated</ToggleGroupItem>
            </ToggleGroup>
            <p className="text-muted-foreground">
              {choice === "same_as"
                ? "This passage is added as more evidence for the existing memory."
                : choice === "updates"
                  ? "The existing memory is kept as history, marked as replaced by this one."
                  : "Both are kept as separate memories."}
            </p>
          </div>
        )}
        {asksScope && (
          <div className="flex flex-col gap-2 text-xs">
            <p id={`scope-${candidate.id}`} className="text-muted-foreground">
              How often is this true?
            </p>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={scope ?? ""}
              onValueChange={(v) => setScope(v ? (v as ScopeDto) : null)}
              aria-labelledby={`scope-${candidate.id}`}
            >
              {SCOPES.map((s) => (
                <ToggleGroupItem key={s.value} value={s.value}>
                  {s.label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
            {(scope === "most" || scope === "all") && (
              <p className="text-muted-foreground">
                Your journal shows this once so far. Answers will say it may be broader than your entries
                until it appears on at least three different days.
              </p>
            )}
          </div>
        )}
      </CardContent>
      <CardFooter className="justify-end gap-2">
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={() => reject.mutate(candidate.id, { onError: (e) => toast.error(e.message) })}
        >
          <Icon icon={Cancel01Icon} /> Reject
        </Button>
        {!editing && (
          <Button size="sm" variant="outline" disabled={busy} onClick={() => setEditing(true)}>
            <Icon icon={PencilEdit02Icon} /> Edit
          </Button>
        )}
        <Button
          size="sm"
          disabled={busy || text.trim().length === 0 || (asksScope && scope === null)}
          onClick={onApprove}
        >
          <Icon icon={Tick02Icon} /> Approve
        </Button>
      </CardFooter>
    </Card>
  );
}

/** The verbatim passage, with a link to the day it was written. */
export function Evidence({ evidence }: { evidence: MemoryEvidenceDto }) {
  return (
    <figure className="flex flex-col gap-1">
      <blockquote className="border-l-2 pl-3 text-sm text-muted-foreground italic">
        “{evidence.quote}”
      </blockquote>
      <figcaption className="pl-3 text-xs text-muted-foreground">
        <Link to="/today" search={{ date: evidence.localDate }} className="hover:underline">
          {formatDay(evidence.localDate)}
        </Link>
      </figcaption>
    </figure>
  );
}
