import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { NotesUsed } from "./notes-used";

const note = (number: number, title: string, given: boolean, cited: boolean) => ({
  number,
  given,
  cited,
  title,
  path: `${title}.md`,
  excerpt: `Text of ${title}`,
});

describe("NotesUsed", () => {
  it("keeps notes the model never read apart from cited ones, and hides uncited ones", () => {
    render(
      <NotesUsed
        notes={[note(1, "Rye", true, true), note(2, "Budget", true, false), note(3, "Seneca", false, false)]}
      />,
    );
    expect(screen.getByText("From one of your notes")).toBeInTheDocument();
    expect(screen.getByText("Rye")).toBeInTheDocument();
    expect(screen.queryByText("Budget")).toBeNull();
    expect(screen.getByText("Also in your saved notes, not used in the answer")).toBeInTheDocument();
    expect(screen.getByText("Text of Seneca")).toBeInTheDocument();
  });

  it("shows nothing without notes", () => {
    const { container } = render(<NotesUsed notes={[]} />);
    expect(container).toBeEmptyDOMElement();
  });
});
