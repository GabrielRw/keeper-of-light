import { Cancel01Icon, File01Icon, Upload04Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { type ChangeEvent, type DragEvent, type ReactNode, useRef, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import type { AuthorshipDto, StyleLabelDto } from "@/lib/ipc/bindings";
import { type ImportReport, readSampleFile, useImportWritingSamples } from "@/lib/ipc/queries";

import {
  ACCEPT,
  countSeparators,
  type Draft,
  draftsFor,
  fileProblem,
  fileToBase64,
  MAX_SAMPLE_CHARS,
  newKey,
  SEPARATOR_HINT,
  type StagedSource,
  splitSamples,
  toImportItems,
  unconfirmed,
} from "./add-samples";
import { ImportResult } from "./import-dialog";
import { BulkLabels, LabelChip, unconfirmedHint } from "./label-chip";
import { AUTHORSHIP_TEXT, AUTHORSHIPS, LABEL_TEXT } from "./labels";
import { styleName } from "./readiness";

type Problem = { key: string; name: string; reason: string };

/**
 * The quick ways to add samples on the Samples tab (ADR 0009): a paste area,
 * and .txt / .md / .pdf files dropped anywhere on `children` or picked with
 * a button. Every sample is previewed, editable and removable before saving.
 *
 * With `fixedLabel` (a style card's "Edit Samples") everything added is
 * saved with that context, named in the heading. Without it, each sample has
 * its own label chip in the preview; a label suggested from cheap signals
 * stays marked as a suggestion, and saving waits until the owner confirms or
 * changes it. No label is ever saved that the owner has not seen.
 */
export function AddSamples({
  profileId,
  profileName,
  fixedLabel,
  onLeaveStyle,
  children,
}: {
  /** The writing profile the samples teach. */
  profileId: string;
  profileName?: string;
  fixedLabel?: StyleLabelDto;
  /** Close this style's samples. */
  onLeaveStyle?: () => void;
  children?: ReactNode;
}) {
  const [paste, setPaste] = useState("");
  const [sources, setSources] = useState<StagedSource[]>([]);
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [problems, setProblems] = useState<Problem[]>([]);
  const [reading, setReading] = useState(0);
  const [dragging, setDragging] = useState(false);
  const [authorship, setAuthorship] = useState<AuthorshipDto | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const importer = useImportWritingSamples();
  const filesInput = useRef<HTMLInputElement>(null);

  const stage = (source: StagedSource) => {
    setSources((s) => [...s, source]);
    setDrafts((d) => [...d, ...draftsFor(source, fixedLabel)]);
  };

  const pastePieces = splitSamples(paste).length;
  const onAddPaste = () => {
    if (!paste.trim()) return;
    stage({
      key: newKey("paste"),
      path: null,
      name: "Pasted text",
      raw: paste,
      split: true,
      writtenAtMs: null,
      writtenAtOffsetMinutes: null,
    });
    setPaste("");
  };

  const addFiles = async (files: File[]) => {
    if (files.length === 0) return;
    setReading((n) => n + files.length);
    for (const file of files) {
      const problem = fileProblem(file);
      try {
        if (problem) {
          setProblems((p) => [...p, { key: newKey("problem"), name: file.name, reason: problem }]);
          continue;
        }
        const raw = await readSampleFile(file.name, await fileToBase64(file));
        const modified = file.lastModified;
        stage({
          key: newKey("file"),
          path: file.name,
          name: file.name,
          raw,
          split: countSeparators(raw) > 0,
          writtenAtMs: modified > 0 ? modified : null,
          writtenAtOffsetMinutes: modified > 0 ? -new Date(modified).getTimezoneOffset() : null,
        });
      } catch (e) {
        const reason =
          e && typeof e === "object" && "message" in e ? String(e.message) : "it could not be read";
        setProblems((p) => [...p, { key: newKey("problem"), name: file.name, reason }]);
      } finally {
        setReading((n) => n - 1);
      }
    }
  };

  const onPick = (e: ChangeEvent<HTMLInputElement>) => {
    const picked = Array.from(e.target.files ?? []);
    e.target.value = "";
    void addFiles(picked);
  };

  const hasFiles = (e: DragEvent) => Array.from(e.dataTransfer.types).includes("Files");
  const onDragOver = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    setDragging(true);
  };
  const onDragLeave = (e: DragEvent<HTMLDivElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false);
  };
  const onDrop = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    setDragging(false);
    void addFiles(Array.from(e.dataTransfer.files));
  };

  const setSplit = (key: string, split: boolean) => {
    const source = sources.find((s) => s.key === key);
    if (!source) return;
    const next = { ...source, split };
    setSources((all) => all.map((s) => (s.key === key ? next : s)));
    setDrafts((all) => {
      const at = all.findIndex((d) => d.sourceKey === key);
      const old = all.filter((d) => d.sourceKey === key);
      const rest = all.filter((d) => d.sourceKey !== key);
      // A label the owner chose for all of this source's samples carries over.
      const chosen =
        old.length > 0 && old.every((d) => d.suggested === null && d.label === old[0].label)
          ? old[0].label
          : undefined;
      const fresh = draftsFor(next, fixedLabel).map((d) =>
        chosen === undefined ? d : { ...d, label: chosen, suggested: null },
      );
      rest.splice(at < 0 ? rest.length : at, 0, ...fresh);
      return rest;
    });
  };
  const editDraft = (key: string, change: Partial<Draft>) =>
    setDrafts((all) => all.map((d) => (d.key === key ? { ...d, ...change } : d)));
  const removeDraft = (key: string) => {
    const left = drafts.filter((d) => d.key !== key);
    setDrafts(left);
    setSources((all) => all.filter((s) => left.some((d) => d.sourceKey === s.key)));
  };
  const clear = () => {
    setSources([]);
    setDrafts([]);
    setReport(null);
  };

  const setAllLabels = (label: StyleLabelDto | null) =>
    setDrafts((all) => all.map((d) => ({ ...d, label, suggested: null })));
  const confirmAll = () => setDrafts((all) => all.map((d) => ({ ...d, suggested: null })));

  const items = toImportItems(drafts, sources);
  const waiting = unconfirmed(drafts).length;
  const canSave =
    items.length > 0 && authorship !== null && waiting === 0 && !importer.isPending && reading === 0;
  const style = fixedLabel ? styleName(fixedLabel, LABEL_TEXT[fixedLabel]) : null;
  const onSave = () => {
    if (!authorship) return;
    importer.mutate(
      { profileId, items, authorship },
      {
        onSuccess: (r) => {
          const n = r.imported.length;
          clear();
          if (r.skipped.length === 0) toast.success(n === 1 ? "1 sample saved" : `${n} samples saved`);
          else setReport(r);
        },
        onError: (e) => toast.error(e.message),
      },
    );
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: drop target; the file button is the keyboard path
    <div
      className="relative flex flex-col gap-3"
      onDragEnter={onDragOver}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      data-testid="sample-drop-zone"
    >
      {dragging && (
        <div className="pointer-events-none absolute inset-0 z-10 flex items-start justify-center rounded-xl border-2 border-dashed border-primary bg-background/80 pt-16">
          <p className="text-sm font-medium">Drop .txt, .md or .pdf files to preview them</p>
        </div>
      )}

      <Card size="sm">
        <CardHeader>
          <CardTitle>
            {style ? `Add ${style} samples` : "Add samples"}
            {profileName && <span className="font-normal text-muted-foreground"> · {profileName}</span>}
          </CardTitle>
          {fixedLabel && onLeaveStyle && (
            <CardAction>
              <Button
                size="xs"
                variant="ghost"
                disabled={drafts.length > 0}
                title={drafts.length > 0 ? "Save or discard the samples in review first" : undefined}
                onClick={onLeaveStyle}
              >
                Done
              </Button>
            </CardAction>
          )}
        </CardHeader>
        <CardContent className="flex flex-col gap-2">
          <Textarea
            aria-label="Paste samples"
            placeholder={`Paste one sample, or several with a line containing only ${SEPARATOR_HINT} between them`}
            value={paste}
            onChange={(e) => setPaste(e.target.value)}
            className="max-h-60 min-h-24"
          />
          <div className="flex flex-wrap items-center gap-2">
            <Button size="sm" disabled={pastePieces === 0} onClick={onAddPaste}>
              {pastePieces > 1 ? `Add as ${pastePieces} samples` : "Add as sample"}
            </Button>
            <Button size="sm" variant="outline" onClick={() => filesInput.current?.click()}>
              <Icon icon={File01Icon} />
              Choose files
            </Button>
            <input
              ref={filesInput}
              type="file"
              multiple
              accept={ACCEPT}
              className="hidden"
              data-testid="sample-files-input"
              onChange={onPick}
            />
            <span className="text-xs text-muted-foreground">
              {reading > 0
                ? "Reading files…"
                : `One sample per paste or file. To split, put a line with only ${SEPARATOR_HINT} between samples.`}
            </span>
          </div>
        </CardContent>
      </Card>

      {problems.length > 0 && (
        <ul
          className="flex flex-col gap-1 rounded-md border border-destructive/40 p-2 text-xs"
          aria-label="Files not added"
        >
          {problems.map((p) => (
            <li key={p.key} className="flex items-start justify-between gap-2">
              <span>
                <span className="font-medium">{p.name}</span>{" "}
                <span className="text-destructive">was not added: {p.reason}.</span>
              </span>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={`Dismiss the message about ${p.name}`}
                onClick={() => setProblems((all) => all.filter((x) => x.key !== p.key))}
              >
                <Icon icon={Cancel01Icon} />
              </Button>
            </li>
          ))}
        </ul>
      )}

      {report && (
        <Card size="sm">
          <CardContent className="flex flex-col gap-2">
            <ImportResult report={report} />
            <Button size="sm" variant="outline" className="self-end" onClick={() => setReport(null)}>
              Done
            </Button>
          </CardContent>
        </Card>
      )}

      {drafts.length > 0 && (
        <Card size="sm">
          <CardHeader>
            <CardTitle>
              Review {drafts.length === 1 ? "1" : drafts.length}
              {style ? ` ${style}` : ""} {drafts.length === 1 ? "sample" : "samples"} before saving
            </CardTitle>
            <CardDescription>
              {fixedLabel
                ? "Fix the text, rename, or remove what should not be kept."
                : "Fix the text, rename, set each context, or remove what should not be kept."}
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-4">
            {!fixedLabel && (
              <BulkLabels unconfirmed={waiting} onSetAll={setAllLabels} onConfirmAll={confirmAll} />
            )}
            {sources.map((source) => (
              <SourceReview
                key={source.key}
                source={source}
                drafts={drafts.filter((d) => d.sourceKey === source.key)}
                onSplit={(split) => setSplit(source.key, split)}
                showLabels={!fixedLabel}
                onEdit={editDraft}
                onRemove={removeDraft}
              />
            ))}

            <div className="flex flex-col gap-1.5 sm:max-w-[50%]">
              <span className="text-sm font-medium">Who wrote these?</span>
              <Select
                value={authorship ?? undefined}
                onValueChange={(v) => setAuthorship(v as AuthorshipDto)}
              >
                <SelectTrigger className="w-full" aria-label="Who wrote these?">
                  <SelectValue placeholder="Choose" />
                </SelectTrigger>
                <SelectContent>
                  {AUTHORSHIPS.map((a) => (
                    <SelectItem key={a} value={a}>
                      {AUTHORSHIP_TEXT[a]}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <p className="text-xs text-muted-foreground">
              Only writing you say is yours is used as your style. You can change this per sample later.
            </p>
            <div className="flex flex-wrap items-center justify-end gap-2">
              {unconfirmedHint(waiting) && (
                <span className="mr-auto text-xs text-muted-foreground">{unconfirmedHint(waiting)}</span>
              )}
              <Button size="sm" variant="outline" disabled={importer.isPending} onClick={clear}>
                Discard all
              </Button>
              <Button size="sm" disabled={!canSave} onClick={onSave}>
                <Icon icon={Upload04Icon} />
                {importer.isPending
                  ? "Saving…"
                  : items.length === 1
                    ? "Save 1 sample"
                    : `Save ${items.length} samples`}
              </Button>
            </div>
          </CardContent>
        </Card>
      )}

      {children}
    </div>
  );
}

/** The samples one paste or file gave, with a split switch when it has separator lines. */
function SourceReview({
  source,
  drafts,
  onSplit,
  showLabels,
  onEdit,
  onRemove,
}: {
  source: StagedSource;
  drafts: Draft[];
  onSplit: (split: boolean) => void;
  /** A label chip per sample (adding to any style). */
  showLabels: boolean;
  onEdit: (key: string, change: Partial<Draft>) => void;
  onRemove: (key: string) => void;
}) {
  const separators = countSeparators(source.raw);
  return (
    <section className="flex flex-col gap-2" aria-label={source.name}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="truncate text-xs font-medium text-muted-foreground">{source.name}</p>
        {separators > 0 && (
          <Button size="xs" variant="ghost" onClick={() => onSplit(!source.split)}>
            {source.split ? "Keep as one sample" : `Split at ${SEPARATOR_HINT} lines`}
          </Button>
        )}
      </div>
      {drafts.map((d) => {
        const chars = d.text.length;
        return (
          <div key={d.key} className="flex flex-col gap-1.5 rounded-md border p-2">
            <div className="flex items-center gap-2">
              <Input
                aria-label="Sample title"
                placeholder={source.path ? "Title (from the file name)" : "Title (from the first line)"}
                value={d.title}
                maxLength={120}
                onChange={(e) => onEdit(d.key, { title: e.target.value })}
                className="h-8"
              />
              {showLabels && (
                <LabelChip
                  label={d.label}
                  suggested={d.suggested}
                  onChange={(label) => onEdit(d.key, { label, suggested: null })}
                  onConfirm={() => onEdit(d.key, { suggested: null })}
                />
              )}
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label="Remove this sample"
                onClick={() => onRemove(d.key)}
              >
                <Icon icon={Cancel01Icon} />
              </Button>
            </div>
            <Textarea
              aria-label="Sample text"
              value={d.text}
              onChange={(e) => onEdit(d.key, { text: e.target.value })}
              className="max-h-48 min-h-16 text-sm"
            />
            <p
              className={
                chars > MAX_SAMPLE_CHARS ? "text-xs text-destructive" : "text-xs text-muted-foreground"
              }
            >
              {chars.toLocaleString()} characters
              {chars > MAX_SAMPLE_CHARS &&
                ` · too long to save (${MAX_SAMPLE_CHARS.toLocaleString()} at most): split it`}
            </p>
          </div>
        );
      })}
    </section>
  );
}
