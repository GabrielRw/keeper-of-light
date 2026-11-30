import { File01Icon, FolderOpenIcon, Upload04Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { type ChangeEvent, useRef, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type { AuthorshipDto, StyleLabelDto } from "@/lib/ipc/bindings";
import {
  type ImportReport,
  type LabelledUpload,
  type SampleUpload,
  useImportWritingSamples,
} from "@/lib/ipc/queries";

import { BulkLabels, LabelChip, unconfirmedHint } from "./label-chip";
import { AUTHORSHIP_TEXT, AUTHORSHIPS } from "./labels";
import { readSampleFiles } from "./read-files";
import { suggestLabel } from "./suggest-label";

/** A file to import, with the label on its chip (`suggested`: why, while unconfirmed). */
export type FileRow = { upload: SampleUpload; label: StyleLabelDto | null; suggested: string | null };

/** Rows for the files read, each with a suggested label when cheap signals give one. */
export function rowsFor(uploads: SampleUpload[]): FileRow[] {
  return uploads.map((upload) => {
    const s = suggestLabel(upload.path ?? null, upload.text);
    return { upload, label: s?.label ?? null, suggested: s?.reason ?? null };
  });
}

type Source = "files" | "paste";

/**
 * Import pasted text, files or a folder. The owner says who wrote the batch,
 * and sees and can change each file's context label before importing.
 */
export function ImportDialog({ profileId, profileName }: { profileId: string; profileName?: string }) {
  const [open, setOpen] = useState(false);
  const [source, setSource] = useState<Source>("files");
  const [files, setFiles] = useState<{ rows: FileRow[]; ignored: string[] } | null>(null);
  const [reading, setReading] = useState(false);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [authorship, setAuthorship] = useState<AuthorshipDto | null>(null);
  const [pasteLabel, setPasteLabel] = useState<StyleLabelDto | null>(null);
  const [progress, setProgress] = useState(0);
  const [report, setReport] = useState<ImportReport | null>(null);
  const importer = useImportWritingSamples();
  const filesInput = useRef<HTMLInputElement>(null);
  const folderInput = useRef<HTMLInputElement>(null);

  const reset = () => {
    setFiles(null);
    setTitle("");
    setText("");
    setAuthorship(null);
    setPasteLabel(null);
    setProgress(0);
    setReport(null);
  };

  const onPick = async (e: ChangeEvent<HTMLInputElement>) => {
    const picked = Array.from(e.target.files ?? []);
    e.target.value = "";
    if (picked.length === 0) return;
    setReading(true);
    try {
      const read = await readSampleFiles(picked);
      setFiles({ rows: rowsFor(read.uploads), ignored: read.ignored });
    } catch {
      toast.error("These files could not be read.");
    } finally {
      setReading(false);
    }
  };

  const rows = files?.rows ?? [];
  const editRow = (i: number, change: Partial<FileRow>) =>
    setFiles((f) => f && { ...f, rows: f.rows.map((r, j) => (j === i ? { ...r, ...change } : r)) });
  const setAll = (label: StyleLabelDto | null) =>
    setFiles((f) => f && { ...f, rows: f.rows.map((r) => ({ ...r, label, suggested: null })) });
  const confirmAll = () =>
    setFiles((f) => f && { ...f, rows: f.rows.map((r) => ({ ...r, suggested: null })) });

  const items: LabelledUpload[] =
    source === "files"
      ? rows.map(({ upload, label }) => ({ upload, label }))
      : text.trim()
        ? [
            {
              upload: {
                path: null,
                title: title.trim() || null,
                text,
                writtenAtMs: null,
                writtenAtOffsetMinutes: null,
              },
              label: pasteLabel,
            },
          ]
        : [];
  const waiting = source === "files" ? rows.filter((r) => r.suggested !== null).length : 0;
  const canImport =
    items.length > 0 && authorship !== null && waiting === 0 && !importer.isPending && !reading;

  const onImport = () => {
    if (!authorship) return;
    setProgress(0);
    importer.mutate(
      { profileId, items, authorship, onProgress: setProgress },
      {
        onSuccess: (r) => {
          const n = r.imported.length;
          if (r.skipped.length === 0) {
            toast.success(n === 1 ? "1 sample imported" : `${n} samples imported`);
            setOpen(false);
            reset();
          } else {
            setReport(r);
          }
        },
        onError: (e) => toast.error(e.message),
      },
    );
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (importer.isPending) return;
        setOpen(o);
        if (!o) reset();
      }}
    >
      <DialogTrigger asChild>
        <Button size="sm">
          <Icon icon={Upload04Icon} />
          Import
        </Button>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Import writing{profileName ? ` into ${profileName}` : ""}</DialogTitle>
          <DialogDescription>
            Plain text and Markdown, kept exactly as written. Everything stays on this Mac.
          </DialogDescription>
        </DialogHeader>

        {report ? (
          <ImportResult report={report} />
        ) : (
          <div className="flex flex-col gap-4">
            <Tabs value={source} onValueChange={(v) => setSource(v as Source)}>
              <TabsList>
                <TabsTrigger value="files">Files</TabsTrigger>
                <TabsTrigger value="paste">Paste</TabsTrigger>
              </TabsList>
              <TabsContent value="files" className="mt-2 flex flex-col gap-2">
                <div className="flex gap-2">
                  <Button variant="outline" size="sm" onClick={() => filesInput.current?.click()}>
                    <Icon icon={File01Icon} />
                    Choose files
                  </Button>
                  <Button variant="outline" size="sm" onClick={() => folderInput.current?.click()}>
                    <Icon icon={FolderOpenIcon} />
                    Choose a folder
                  </Button>
                  <input
                    ref={filesInput}
                    type="file"
                    multiple
                    accept=".txt,.md,.markdown,text/plain,text/markdown"
                    className="hidden"
                    onChange={onPick}
                  />
                  <input
                    ref={(el) => {
                      folderInput.current = el;
                      el?.setAttribute("webkitdirectory", "");
                    }}
                    type="file"
                    className="hidden"
                    onChange={onPick}
                  />
                </div>
                <p className="text-xs text-muted-foreground">
                  {reading
                    ? "Reading files…"
                    : files
                      ? `${rows.length} ${rows.length === 1 ? "file" : "files"} ready` +
                        (files.ignored.length > 0 ? ` · ${files.ignored.length} other files ignored` : "")
                      : "A folder includes its subfolders. Other file types are ignored."}
                </p>
                {rows.length > 0 && (
                  <>
                    <BulkLabels unconfirmed={waiting} onSetAll={setAll} onConfirmAll={confirmAll} />
                    <ul
                      className="max-h-60 overflow-y-auto rounded-md border text-xs"
                      aria-label="Files to import"
                    >
                      {rows.map((r, i) => (
                        <li
                          key={r.upload.path ?? i}
                          className="flex items-center justify-between gap-2 border-b px-2 py-1 last:border-b-0"
                        >
                          <span className="truncate">{r.upload.path}</span>
                          <LabelChip
                            label={r.label}
                            suggested={r.suggested}
                            onChange={(label) => editRow(i, { label, suggested: null })}
                            onConfirm={() => editRow(i, { suggested: null })}
                          />
                        </li>
                      ))}
                    </ul>
                  </>
                )}
              </TabsContent>
              <TabsContent value="paste" className="mt-2 flex flex-col gap-2">
                <div className="flex items-center gap-2">
                  <Input
                    placeholder="Title (optional)"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    maxLength={120}
                  />
                  <LabelChip
                    label={pasteLabel}
                    suggested={null}
                    onChange={setPasteLabel}
                    onConfirm={() => {}}
                  />
                </div>
                <Textarea
                  placeholder="Paste something you or someone else wrote"
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  className="max-h-60 min-h-32"
                />
              </TabsContent>
            </Tabs>

            <div className="flex flex-col gap-1.5 sm:max-w-[50%]">
              <span className="text-sm font-medium">Who wrote this?</span>
              <Select
                value={authorship ?? undefined}
                onValueChange={(v) => setAuthorship(v as AuthorshipDto)}
              >
                <SelectTrigger className="w-full" aria-label="Who wrote this?">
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
            {unconfirmedHint(waiting) && (
              <p className="text-xs text-muted-foreground">{unconfirmedHint(waiting)}</p>
            )}
            {importer.isPending && items.length > 1 && (
              <Progress value={(progress / items.length) * 100} aria-label="Import progress" />
            )}
          </div>
        )}

        <DialogFooter>
          {report ? (
            <Button
              onClick={() => {
                setOpen(false);
                reset();
              }}
            >
              Done
            </Button>
          ) : (
            <Button disabled={!canImport} onClick={onImport}>
              {importer.isPending ? "Importing…" : "Import"}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Shown when some samples were not imported, so the owner knows which and why. */
export function ImportResult({ report }: { report: ImportReport }) {
  const n = report.imported.length;
  return (
    <div className="flex flex-col gap-2">
      <p className="text-sm">
        {n === 1 ? "1 sample imported." : `${n} samples imported.`} {report.skipped.length} not imported:
      </p>
      <ul className="max-h-60 overflow-y-auto rounded-md border text-xs">
        {report.skipped.map((s, i) => (
          // Names can repeat (two pasted texts without a title).
          // biome-ignore lint/suspicious/noArrayIndexKey: static list
          <li key={i} className="flex justify-between gap-3 border-b px-2 py-1.5 last:border-b-0">
            <span className="truncate">{s.name}</span>
            <span className="shrink-0 text-muted-foreground">{s.reason}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
