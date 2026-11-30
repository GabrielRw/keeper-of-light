import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { SearchHitDto } from "@/lib/ipc/bindings";
import { SearchResultItem } from "./search-result";

const hit = (over: Partial<SearchHitDto>): SearchHitDto => ({
  entry: {
    id: "0190f000-0000-7000-8000-000000000001",
    text: "Trop de café hier soir.",
    createdAtMs: Date.UTC(2026, 10, 16, 7, 4),
    utcOffsetMinutes: 60,
    localDate: "2026-11-16",
    scope: "private_only",
    author: "user",
  },
  snippet: [
    { text: "Trop de ", highlight: false },
    { text: "café", highlight: true },
    { text: " hier soir.", highlight: false },
  ],
  matchedByKeyword: true,
  matchedByMeaning: false,
  ...over,
});

describe("SearchResultItem", () => {
  it("marks matched words and says why it matched", () => {
    const { container } = render(<SearchResultItem hit={hit({})} />);
    expect(container.querySelector("mark")?.textContent).toBe("café");
    expect(screen.getByText("words")).toBeInTheDocument();
    expect(screen.queryByText("meaning")).not.toBeInTheDocument();
  });

  it("labels meaning-only hits", () => {
    render(<SearchResultItem hit={hit({ matchedByKeyword: false, matchedByMeaning: true })} />);
    expect(screen.getByText("meaning")).toBeInTheDocument();
    expect(screen.queryByText("words")).not.toBeInTheDocument();
  });
});
