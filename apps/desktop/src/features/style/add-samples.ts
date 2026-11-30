// Quick ways to add writing samples (ADR 0009): paste one or several, or
// drop / pick .txt, .md and .pdf files. Everything here is staged for the
// owner to review; nothing is saved until they choose who wrote it.

import type { StyleLabelDto } from "@/lib/ipc/bindings";
import type { LabelledUpload, SampleUpload } from "@/lib/ipc/queries";

import { suggestLabel } from "./suggest-label";

/**
 * The separator between samples in one paste or file: a line with only
 * three or more `=` signs (spaces around it are allowed). Chosen over `---`,
 * which Markdown uses for rules and front matter, and over blank lines,
 * which separate paragraphs inside one sample.
 */
export const SEPARATOR = /^[ \t]*={3,}[ \t]*$/;
export const SEPARATOR_HINT = "===";

/** File types read for samples; kept in sync with `SUPPORTED_EXTENSIONS` in Rust. */
export const FILE_TYPES = ["txt", "md", "markdown", "pdf"] as const;
export const ACCEPT = ".txt,.md,.markdown,.pdf,text/plain,text/markdown,application/pdf";
/** Kept in sync with `MAX_FILE_BYTES` in Rust (20 MB). */
export const MAX_FILE_BYTES = 20 * 1024 * 1024;
/** Kept in sync with `MAX_SAMPLE_CHARS` in Rust. */
export const MAX_SAMPLE_CHARS = 200_000;

/** Lines that separate samples. */
export function countSeparators(text: string): number {
  return text.split(/\r?\n/).filter((l) => SEPARATOR.test(l)).length;
}

/**
 * Split at separator lines. Blank lines around each piece are dropped; the
 * text inside a piece is kept exactly. Empty pieces disappear.
 */
export function splitSamples(text: string): string[] {
  const pieces: string[][] = [[]];
  for (const line of text.split(/\r?\n/)) {
    if (SEPARATOR.test(line)) pieces.push([]);
    else pieces[pieces.length - 1].push(line);
  }
  return pieces.map((lines) => trimBlankLines(lines.join("\n"))).filter((p) => p.trim() !== "");
}

/** Remove leading and trailing blank lines (not the indentation of the first line). */
function trimBlankLines(text: string): string {
  return text
    .replace(/^(?:[ \t]*\n)+/, "")
    .replace(/(?:\n[ \t]*)+$/, "")
    .replace(/^[ \t]+$/, "");
}

export function extensionOf(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? "";
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot + 1).toLowerCase() : "";
}

/** The file name without folders or extension. */
export function stemOf(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? name;
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}

/** Why a file is refused before it is read, or `null`. Same words as the Rust reasons. */
export function fileProblem(file: { name: string; size: number }): string | null {
  const base = file.name.split(/[\\/]/).pop() ?? "";
  if (base.startsWith(".") || !(FILE_TYPES as readonly string[]).includes(extensionOf(file.name)))
    return "only .txt, .md and .pdf files can be imported";
  if (file.size > MAX_FILE_BYTES) return "it is larger than 20 MB";
  if (file.size === 0) return "it is empty";
  return null;
}

/** The file's bytes as base64 (what `readSampleFile` takes). */
export function fileToBase64(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error ?? new Error("read failed"));
    reader.onload = () => {
      const url = String(reader.result);
      resolve(url.slice(url.indexOf(",") + 1));
    };
    reader.readAsDataURL(file);
  });
}

/** One sample waiting for review. */
export type Draft = {
  key: string;
  /** The paste or file it came from. */
  sourceKey: string;
  title: string;
  text: string;
  /** The context label shown on the sample's chip; `null` is "No label". */
  label: StyleLabelDto | null;
  /**
   * Why `label` was suggested, while it is an unconfirmed suggestion; `null`
   * once the owner confirmed or chose it (or when nothing was suggested).
   */
  suggested: string | null;
};

/** A paste or a file, with the text it gave (before splitting). */
export type StagedSource = {
  key: string;
  /** File path, or `null` for pasted text. */
  path: string | null;
  /** What the owner sees: the file name, or "Pasted text". */
  name: string;
  raw: string;
  /** Split at separator lines (only offered when the text has some). */
  split: boolean;
  writtenAtMs: number | null;
  writtenAtOffsetMinutes: number | null;
};

let counter = 0;
export const newKey = (prefix: string) => `${prefix}-${++counter}`;

/**
 * The drafts a source gives: one per piece when split, else the whole text.
 * File pieces are titled "name (2 of 3)"; pasted ones get no title, so the
 * app uses their first line. With `fixedLabel` (adding to one style) every
 * draft has that label; otherwise each gets a suggestion when cheap signals
 * give one, else no label.
 */
export function draftsFor(source: StagedSource, fixedLabel?: StyleLabelDto): Draft[] {
  const pieces = source.split ? splitSamples(source.raw) : [trimBlankLines(source.raw)];
  const stem = source.path ? stemOf(source.path) : "";
  return pieces.map((text, i) => {
    const suggestion = fixedLabel ? null : suggestLabel(source.path, text);
    return {
      key: newKey("draft"),
      sourceKey: source.key,
      title: stem && pieces.length > 1 ? `${stem} (${i + 1} of ${pieces.length})` : "",
      text,
      label: fixedLabel ?? suggestion?.label ?? null,
      suggested: suggestion?.reason ?? null,
    };
  });
}

/** Drafts whose label is still an unconfirmed suggestion (saving waits for them). */
export function unconfirmed(drafts: Draft[]): Draft[] {
  return drafts.filter((d) => d.suggested !== null && d.text.trim() !== "");
}

/** What the import command receives for the drafts the owner kept, each with its label. */
export function toImportItems(drafts: Draft[], sources: StagedSource[]): LabelledUpload[] {
  const byKey = new Map(sources.map((s) => [s.key, s]));
  return drafts
    .filter((d) => d.text.trim() !== "")
    .map((d) => {
      const s = byKey.get(d.sourceKey);
      return {
        label: d.label,
        upload: {
          path: s?.path ?? null,
          title: d.title.trim() || null,
          text: d.text,
          writtenAtMs: s?.writtenAtMs ?? null,
          writtenAtOffsetMinutes: s?.writtenAtOffsetMinutes ?? null,
        },
      };
    });
}

/** The uploads alone (labels dropped). */
export function toUploads(drafts: Draft[], sources: StagedSource[]): SampleUpload[] {
  return toImportItems(drafts, sources).map((i) => i.upload);
}
