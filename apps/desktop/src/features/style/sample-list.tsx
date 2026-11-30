import { ViewIcon, Delete02Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useState } from "react";
import { toast } from "sonner";

import { Badge } from "@/components/ui/badge";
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
import { Skeleton } from "@/components/ui/skeleton";
import type { AuthorshipDto, LabelFilterDto, StyleLabelDto } from "@/lib/ipc/bindings";
import {
  useDeleteWritingSample,
  useSetSampleAuthorship,
  useSetSampleLabel,
  useWritingSample,
  useWritingSamples,
  type WritingSample,
} from "@/lib/ipc/queries";

import { AUTHORSHIP_TEXT, AUTHORSHIPS, LABEL_TEXT, LABELS } from "./labels";

type AuthorFilter = AuthorshipDto | "all";
type LabelChoice = StyleLabelDto | "all" | "none";

const toLabelFilter = (c: LabelChoice): LabelFilterDto =>
  c === "all" ? { type: "any" } : c === "none" ? { type: "unlabelled" } : { type: "is", label: c };

/** "2 Jan 2024" in the timezone the instant was recorded in. */
export function formatDate(ms: number, offsetMinutes: number, locale?: string): string {
  return new Date(ms + offsetMinutes * 60_000).toLocaleDateString(locale, {
    day: "numeric",
    month: "short",
    year: "numeric",
    timeZone: "UTC",
  });
}

/**
 * Imported samples with the owner's review controls: authorship, context, view, delete.
 * `fixedLabel`: the list is already scoped to one style (Edit Samples on a
 * style card), so the author and context filters are hidden.
 * `readOnly` (a demo profile, ADR 0012): view only.
 */
export function SampleList({
  profileId,
  fixedLabel,
  readOnly = false,
}: {
  profileId: string;
  fixedLabel?: StyleLabelDto;
  readOnly?: boolean;
}) {
  const [author, setAuthor] = useState<AuthorFilter>("all");
  const [label, setLabel] = useState<LabelChoice>(fixedLabel ?? "all");
  const samples = useWritingSamples(profileId, author === "all" ? null : author, toLabelFilter(label));
  const [viewing, setViewing] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<WritingSample | null>(null);
  const remove = useDeleteWritingSample();
  const filtered = author !== "all" || label !== "all";

  if (samples.isError) return <p className="text-sm text-destructive">{samples.error.message}</p>;
  const shown = samples.data ?? [];

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        {!fixedLabel && (
          <>
            {!readOnly && (
              <Select value={author} onValueChange={(v) => setAuthor(v as AuthorFilter)}>
                <SelectTrigger size="sm" aria-label="Filter by author">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="all">Anyone</SelectItem>
                  <SelectItem value="user">Written by me</SelectItem>
                  <SelectItem value="unknown">Not sure who wrote it</SelectItem>
                  <SelectItem value="third_party">Someone else</SelectItem>
                  <SelectItem value="ai_generated">AI</SelectItem>
                </SelectContent>
              </Select>
            )}
            <Select value={label} onValueChange={(v) => setLabel(v as LabelChoice)}>
              <SelectTrigger size="sm" aria-label="Filter by context">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="all">All contexts</SelectItem>
                <SelectItem value="none">No label</SelectItem>
                {LABELS.map((l) => (
                  <SelectItem key={l} value={l}>
                    {LABEL_TEXT[l]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </>
        )}
        <span className="ml-auto text-xs text-muted-foreground">
          {shown.length} {shown.length === 1 ? "sample" : "samples"}
        </span>
      </div>

      {samples.isPending && <Skeleton className="h-24 w-full" />}
      {samples.data && shown.length === 0 && (
        <p className="py-8 text-center text-sm text-muted-foreground">
          {filtered ? "No sample matches these filters." : "No writing yet. Import some to get started."}
        </p>
      )}
      {shown.map((s) => (
        <SampleCard
          key={s.id}
          sample={s}
          readOnly={readOnly}
          onView={() => setViewing(s.id)}
          onDelete={() => setDeleting(s)}
        />
      ))}

      <SampleViewer id={viewing} onClose={() => setViewing(null)} />

      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Delete this sample?</DialogTitle>
            <DialogDescription>
              It is erased permanently from this Mac. The original file, if any, is not touched.
            </DialogDescription>
          </DialogHeader>
          {deleting && <p className="text-sm font-medium">{deleting.title}</p>}
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Cancel</Button>
            </DialogClose>
            <Button
              variant="destructive"
              disabled={remove.isPending}
              onClick={() =>
                deleting &&
                remove.mutate(deleting.id, {
                  onSuccess: () => {
                    setDeleting(null);
                    toast.success("Sample deleted");
                  },
                  onError: (e) => toast.error(e.message),
                })
              }
            >
              Delete
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

export function SampleCard({
  sample,
  readOnly = false,
  onView,
  onDelete,
}: {
  sample: WritingSample;
  readOnly?: boolean;
  onView: () => void;
  onDelete: () => void;
}) {
  const setAuthorship = useSetSampleAuthorship();
  const setLabel = useSetSampleLabel();
  const onError = (e: { message: string }) => toast.error(e.message);
  const meta = [
    sample.path ?? "Pasted",
    sample.writtenAtMs !== null && sample.writtenAtOffsetMinutes !== null
      ? `written ${formatDate(sample.writtenAtMs, sample.writtenAtOffsetMinutes)}`
      : `imported ${formatDate(sample.importedAtMs, sample.importedAtOffsetMinutes)}`,
    `${sample.charCount.toLocaleString()} characters`,
  ].join(" · ");

  return (
    <Card size="sm">
      <CardHeader className="flex flex-row items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="truncate text-sm font-medium">{sample.title}</p>
          <p className="truncate text-xs text-muted-foreground" title={meta}>
            {meta}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {readOnly ? (
            <Badge variant="outline">Demo</Badge>
          ) : sample.styleEligible ? (
            <Badge variant="secondary">Your style</Badge>
          ) : sample.authorship === "unknown" ? (
            <Badge variant="outline" className="border-dashed">
              Needs review
            </Badge>
          ) : null}
          <Button size="icon-sm" variant="ghost" aria-label="Read this sample" onClick={onView}>
            <Icon icon={ViewIcon} />
          </Button>
          {!readOnly && (
            <Button size="icon-sm" variant="ghost" aria-label="Delete this sample" onClick={onDelete}>
              <Icon icon={Delete02Icon} />
            </Button>
          )}
        </div>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <p className="line-clamp-2 text-sm text-muted-foreground">{sample.preview}</p>
        {!readOnly && (
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="text-muted-foreground">Written by</span>
            <Select
              value={sample.authorship}
              onValueChange={(v) =>
                setAuthorship.mutate({ id: sample.id, authorship: v as AuthorshipDto }, { onError })
              }
            >
              <SelectTrigger size="sm" aria-label="Who wrote this sample">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {AUTHORSHIPS.map((a) => (
                  <SelectItem key={a} value={a}>
                    {AUTHORSHIP_TEXT[a]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <span className="ml-2 text-muted-foreground">Context</span>
            <Select
              value={sample.label ?? "none"}
              onValueChange={(v) =>
                setLabel.mutate(
                  { id: sample.id, label: v === "none" ? null : (v as StyleLabelDto) },
                  { onError },
                )
              }
            >
              <SelectTrigger size="sm" aria-label="Context of this sample">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="none">No label</SelectItem>
                {LABELS.map((l) => (
                  <SelectItem key={l} value={l}>
                    {LABEL_TEXT[l]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        )}
      </CardContent>
    </Card>
  );
}

/** The full text, exactly as imported. */
function SampleViewer({ id, onClose }: { id: string | null; onClose: () => void }) {
  const detail = useWritingSample(id);
  return (
    <Dialog open={id !== null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{detail.data?.sample.title ?? "Sample"}</DialogTitle>
          <DialogDescription>{detail.data?.sample.path ?? "Pasted text"}</DialogDescription>
        </DialogHeader>
        {detail.isError && <p className="text-sm text-destructive">{detail.error.message}</p>}
        {detail.isPending && id && <Skeleton className="h-40 w-full" />}
        {detail.data && (
          <pre className="max-h-[60vh] overflow-y-auto rounded-md bg-muted p-3 font-sans text-sm whitespace-pre-wrap">
            {detail.data.text}
          </pre>
        )}
      </DialogContent>
    </Dialog>
  );
}
