import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ImportResult, rowsFor } from "./import-dialog";
import { formatDate } from "./sample-list";

describe("ImportResult", () => {
  it("lists each skipped file with its reason", () => {
    render(
      <ImportResult
        report={{
          imported: [],
          skipped: [
            { name: "posts/empty.md", reason: "it is empty" },
            { name: "posts/copy.md", reason: "it is already in Style Studio" },
          ],
        }}
      />,
    );
    expect(screen.getByText(/0 samples imported\. 2 not imported/)).toBeTruthy();
    expect(screen.getByText("posts/copy.md")).toBeTruthy();
    expect(screen.getByText("it is already in Style Studio")).toBeTruthy();
  });
});

describe("formatDate", () => {
  it("uses the offset recorded with the instant", () => {
    // 23:30 UTC on 1 Jan is already 2 Jan in Paris (UTC+1).
    expect(formatDate(Date.UTC(2024, 0, 1, 23, 30), 60, "en-GB")).toBe("2 Jan 2024");
    expect(formatDate(Date.UTC(2024, 0, 1, 23, 30), 0, "en-GB")).toBe("1 Jan 2024");
  });
});

describe("rowsFor", () => {
  it("suggests a label per file from its folder, and none when unsure", () => {
    const upload = (path: string, text: string) => ({
      path,
      title: null,
      text,
      writtenAtMs: null,
      writtenAtOffsetMinutes: null,
    });
    const rows = rowsFor([upload("linkedin/a.md", "Hello"), upload("notes/b.md", "Hello")]);
    expect(rows.map((r) => [r.label, r.suggested])).toEqual([
      ["professional", "from the folder “linkedin”"],
      [null, null],
    ]);
  });
});
