import { describe, expect, it } from "vitest";

import {
  countSeparators,
  draftsFor,
  fileProblem,
  fileToBase64,
  MAX_FILE_BYTES,
  type StagedSource,
  splitSamples,
  toImportItems,
  toUploads,
  unconfirmed,
} from "./add-samples";

const source = (raw: string, path: string | null, split = true): StagedSource => ({
  key: `s-${raw.length}`,
  path,
  name: path ?? "Pasted text",
  raw,
  split,
  writtenAtMs: path ? 1_700_000_000_000 : null,
  writtenAtOffsetMinutes: path ? 60 : null,
});

describe("splitSamples", () => {
  it("splits at lines of only === and trims blank lines around each sample", () => {
    const text = "Salut !\nÇa va ?\n\n===\n\n  Indented first line\n\nSecond paragraph\n  ====  \nDernier";
    expect(splitSamples(text)).toEqual([
      "Salut !\nÇa va ?",
      "  Indented first line\n\nSecond paragraph",
      "Dernier",
    ]);
    expect(countSeparators(text)).toBe(2);
  });

  it("keeps blank-line paragraphs, Markdown rules and inline === in one sample", () => {
    const text = "# Title\n\n---\n\nPara one.\n\nPara two with a == b and x === y.";
    expect(splitSamples(text)).toEqual([text]);
    expect(countSeparators(text)).toBe(0);
  });

  it("drops empty pieces and handles Windows line endings", () => {
    expect(splitSamples("===\r\nA\r\n===\r\n\r\n===\r\nB\r\n===")).toEqual(["A", "B"]);
    expect(splitSamples("  \n===\n ")).toEqual([]);
  });
});

describe("fileProblem", () => {
  it("accepts .txt, .md and .pdf of a sane size", () => {
    for (const name of ["a.txt", "B.MD", "x.markdown", "cv.PDF"])
      expect(fileProblem({ name, size: 10 })).toBeNull();
  });

  it("names unsupported, hidden, empty and oversized files", () => {
    expect(fileProblem({ name: "a.docx", size: 10 })).toBe("only .txt, .md and .pdf files can be imported");
    expect(fileProblem({ name: "photo.jpg", size: 10 })).toMatch(/only \.txt/);
    expect(fileProblem({ name: ".DS_Store", size: 10 })).toMatch(/only \.txt/);
    expect(fileProblem({ name: "Folder", size: 0 })).toMatch(/only \.txt/);
    expect(fileProblem({ name: "a.md", size: 0 })).toBe("it is empty");
    expect(fileProblem({ name: "big.pdf", size: MAX_FILE_BYTES + 1 })).toBe("it is larger than 20 MB");
  });
});

describe("drafts", () => {
  it("titles the pieces of a split file and keeps its path and date", () => {
    const s = source("Un\n===\nDeux", "posts/launch.md");
    const drafts = draftsFor(s);
    expect(drafts.map((d) => [d.title, d.text])).toEqual([
      ["launch (1 of 2)", "Un"],
      ["launch (2 of 2)", "Deux"],
    ]);
    expect(toUploads(drafts, [s])).toEqual([
      {
        path: "posts/launch.md",
        title: "launch (1 of 2)",
        text: "Un",
        writtenAtMs: 1_700_000_000_000,
        writtenAtOffsetMinutes: 60,
      },
      {
        path: "posts/launch.md",
        title: "launch (2 of 2)",
        text: "Deux",
        writtenAtMs: 1_700_000_000_000,
        writtenAtOffsetMinutes: 60,
      },
    ]);
  });

  it("keeps a file whole when not split, and leaves pasted titles to the app", () => {
    expect(draftsFor(source("Un\n===\nDeux", "a.txt", false)).map((d) => d.text)).toEqual(["Un\n===\nDeux"]);
    const pasted = source("Hello\n===\nWorld", null);
    const uploads = toUploads(draftsFor(pasted), [pasted]);
    expect(uploads.map((u) => [u.path, u.title, u.text])).toEqual([
      [null, null, "Hello"],
      [null, null, "World"],
    ]);
  });

  it("skips drafts the owner emptied", () => {
    const s = source("A\n===\nB", null);
    const [a, b] = draftsFor(s);
    expect(toUploads([a, { ...b, text: "  " }], [s]).map((u) => u.text)).toEqual(["A"]);
  });
});

describe("draft labels", () => {
  it("suggests from cheap signals, marked as unconfirmed", () => {
    const s = source("Shipped #today", "notes/a.md");
    const drafts = draftsFor(s);
    expect(drafts.map((d) => [d.label, d.suggested])).toEqual([["social", "short with hashtags"]]);
    expect(unconfirmed(drafts)).toHaveLength(1);
    expect(toImportItems(drafts, [s]).map((i) => i.label)).toEqual(["social"]);
  });

  it("uses the fixed label of a style and suggests nothing", () => {
    const s = source("Shipped #today\n===\nAgain", "x/a.md");
    const drafts = draftsFor(s, "essays");
    expect(drafts.map((d) => [d.label, d.suggested])).toEqual([
      ["essays", null],
      ["essays", null],
    ]);
    expect(unconfirmed(drafts)).toHaveLength(0);
  });
});

describe("fileToBase64", () => {
  it("encodes the exact bytes", async () => {
    const bytes = new Uint8Array([0x25, 0x50, 0x44, 0x46, 0xff, 0x00]);
    expect(await fileToBase64(new Blob([bytes]))).toBe("JVBERv8A");
  });
});
