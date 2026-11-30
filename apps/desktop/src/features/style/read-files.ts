import type { SampleUpload } from "@/lib/ipc/queries";

/**
 * File types the Import dialog reads as text. PDF is read by the Samples tab
 * through `readSampleFile` instead (ADR 0009), never as text here.
 */
const SUPPORTED = new Set(["txt", "md", "markdown"]);

/** The path to keep as provenance: relative to the picked folder, else the name. */
export function filePath(file: File): string {
  return file.webkitRelativePath || file.name;
}

/** Plain text or Markdown by extension; hidden files (".DS_Store", "._x.md") are skipped. */
export function isSupportedFile(path: string): boolean {
  const name = path.split(/[\\/]/).pop() ?? "";
  if (name.startsWith(".")) return false;
  const dot = name.lastIndexOf(".");
  return dot > 0 && SUPPORTED.has(name.slice(dot + 1).toLowerCase());
}

/**
 * Read the supported files as text. Everything else is listed in `ignored`
 * (never read). The modification time becomes "written at", with the UTC
 * offset that applied on that date.
 */
export async function readSampleFiles(
  files: File[],
): Promise<{ uploads: SampleUpload[]; ignored: string[] }> {
  const uploads: SampleUpload[] = [];
  const ignored: string[] = [];
  for (const file of files) {
    const path = filePath(file);
    if (!isSupportedFile(path)) {
      ignored.push(path);
      continue;
    }
    const modified = file.lastModified;
    uploads.push({
      path,
      title: null,
      text: await file.text(),
      writtenAtMs: modified > 0 ? modified : null,
      writtenAtOffsetMinutes: modified > 0 ? -new Date(modified).getTimezoneOffset() : null,
    });
  }
  uploads.sort((a, b) => (a.path ?? "").localeCompare(b.path ?? ""));
  return { uploads, ignored };
}
