import { describe, expect, it } from "vitest";

import { isSupportedFile, readSampleFiles } from "./read-files";

describe("isSupportedFile", () => {
  it("accepts plain text and Markdown only", () => {
    for (const ok of ["a.txt", "posts/B.MD", "x.markdown", "dir.v2/essay.md"])
      expect(isSupportedFile(ok)).toBe(true);
    for (const bad of ["a.pdf", ".md", "README", ".DS_Store", "posts/._draft.md", "a.md.zip"])
      expect(isSupportedFile(bad)).toBe(false);
  });
});

describe("readSampleFiles", () => {
  it("reads supported files, keeps their path and date, and lists the rest", async () => {
    const md = new File(["# Titre\nCorps"], "launch.md", { lastModified: Date.UTC(2024, 0, 2) });
    const pdf = new File(["%PDF"], "cv.pdf");
    const { uploads, ignored } = await readSampleFiles([pdf, md]);
    expect(ignored).toEqual(["cv.pdf"]);
    expect(uploads).toHaveLength(1);
    expect(uploads[0]).toMatchObject({
      path: "launch.md",
      text: "# Titre\nCorps",
      writtenAtMs: Date.UTC(2024, 0, 2),
    });
    expect(typeof uploads[0].writtenAtOffsetMinutes).toBe("number");
  });
});
