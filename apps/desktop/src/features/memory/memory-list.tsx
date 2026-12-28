import { Delete02Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { Toggle } from "@/components/ui/toggle";
import { formatDay } from "@/features/journal/dates";
import type { MemoryKindDto } from "@/lib/ipc/bindings";
import { type Memory, useConfirmMemory, useForgetMemory, useMemories } from "@/lib/ipc/queries";

import { KindBadge } from "./kind-badge";
import { KIND_LABEL, KINDS } from "./kinds";
import { Evidence } from "./review-queue";

/** Approved memories, filterable by kind, with their history and a way to forget. */
export function MemoryList() {
  const [history, setHistory] = useState(false);
  const [kind, setKind] = useState<MemoryKindDto | "all">("all");
  const memories = useMemories(history);
  const [forgetting, setForgetting] = useState<Memory | null>(null);
  const forget = useForgetMemory();

  if (memories.isError) return <p className="text-sm text-destructive">{memories.error.message}</p>;
  const all = memories.data ?? [];
  const shown = kind === "all" ? all : all.filter((m) => m.kind === kind);
  const byId = new Map(all.map((m) => [m.id, m]));

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <Select value={kind} onValueChange={(v) => setKind(v as MemoryKindDto | "all")}>
          <SelectTrigger size="sm" aria-label="Filter by kind">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">All kinds</SelectItem>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {KIND_LABEL[k]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Toggle size="sm" variant="outline" pressed={history} onPressedChange={setHistory}>
          Show replaced
        </Toggle>
        <span className="ml-auto text-xs text-muted-foreground">
          {shown.length} {shown.length === 1 ? "memory" : "memories"}
        </span>
      </div>
      {memories.data && shown.length === 0 && (
        <p className="py-8 text-center text-sm text-muted-foreground">
          {all.length === 0 ? "No memories yet. Approve proposals in Review." : "No memory of this kind."}
        </p>
      )}
      {shown.map((m) => (
        <Card key={m.id} size="sm" className={m.supersededBy ? "opacity-60" : undefined}>
          <CardHeader className="flex flex-row items-start justify-between gap-3">
            <div className="flex flex-col gap-0.5">
              <p className="text-sm font-medium">{m.statement}</p>
              <p className="text-xs text-muted-foreground">
                As of {formatDay(m.asOf)}
                {m.supersededBy && byId.get(m.supersededBy) && (
                  <> · replaced by “{byId.get(m.supersededBy)?.statement}”</>
                )}
                {m.supersededBy && !byId.get(m.supersededBy) && <> · replaced by a newer memory</>}
              </p>
            </div>
            <div className="flex shrink-0 items-center gap-1">
              <KindBadge kind={m.kind} />
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label="Forget this memory"
                onClick={() => setForgetting(m)}
              >
                <Icon icon={Delete02Icon} />
              </Button>
            </div>
          </CardHeader>
          <CardContent className="flex flex-col gap-2">
            {m.needsReview && <CheckWording memory={m} onForget={() => setForgetting(m)} />}
            {m.evidence.map((e) => (
              <Evidence key={`${e.writtenAtMs}-${e.quote}`} evidence={e} />
            ))}
          </CardContent>
        </Card>
      ))}
      <Dialog open={!!forgetting} onOpenChange={(o) => !o && setForgetting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Forget this memory?</DialogTitle>
            <DialogDescription>
              It is erased permanently, along with agent answers that used it. Your journal entries are not
              changed, and the same idea will not be proposed again.
            </DialogDescription>
          </DialogHeader>
          {forgetting && <p className="text-sm">“{forgetting.statement}”</p>}
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Cancel</Button>
            </DialogClose>
            <Button
              variant="destructive"
              disabled={forget.isPending}
              onClick={() =>
                forgetting &&
                forget.mutate(forgetting.id, {
                  onSuccess: () => {
                    setForgetting(null);
                    toast.success("Memory forgotten");
                  },
                  onError: (e) => toast.error(e.message),
                })
              }
            >
              Forget
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

/**
 * A memory whose entry was edited or deleted while another entry still
 * supports it. Its wording may repeat what was removed, so it stays out of
 * answers until the owner keeps it (as is or rewritten) or forgets it.
 */
function CheckWording({ memory, onForget }: { memory: Memory; onForget: () => void }) {
  const [text, setText] = useState(memory.statement);
  const confirm = useConfirmMemory();
  const changed = text.trim() !== memory.statement;
  return (
    <div className="flex flex-col gap-2 rounded-md border border-dashed p-3">
      <p className="text-xs text-muted-foreground">
        An entry this memory came from was changed or deleted. It still rests on the entry below, but its
        wording may repeat what was removed. It isn’t used in answers until you check it.
      </p>
      <Textarea
        aria-label="Memory wording"
        value={text}
        onChange={(e) => setText(e.target.value)}
        className="min-h-16 text-sm"
      />
      <div className="flex gap-2">
        <Button
          size="sm"
          disabled={confirm.isPending || !text.trim()}
          onClick={() =>
            confirm.mutate(
              { id: memory.id, statement: changed ? text : undefined },
              {
                onSuccess: () => toast.success("Memory kept"),
                onError: (e) => toast.error(e.message),
              },
            )
          }
        >
          {changed ? "Keep with this wording" : "Keep"}
        </Button>
        <Button size="sm" variant="outline" onClick={onForget}>
          Forget
        </Button>
      </div>
    </div>
  );
}
