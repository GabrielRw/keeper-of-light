import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from "@tanstack/react-router";
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AnswerText } from "./answer-text";

function renderWithRouter(ui: React.ReactNode) {
  const router = createRouter({
    routeTree: createRootRoute({ component: () => ui }),
    history: createMemoryHistory(),
  });
  return render(<RouterProvider router={router} />);
}

const citations = [
  { number: 1, entryId: "0190f000-0000-7000-8000-000000000001", localDate: "2026-11-10" },
  { number: 2, entryId: "0190f000-0000-7000-8000-000000000002", localDate: "2026-11-12" },
];

describe("AnswerText", () => {
  it("turns [n] and [1, 2] citations into links to the entries", async () => {
    renderWithRouter(
      <AnswerText text="Tu as refusé Lyon [2]. Voir aussi [1, 2] et [9]." citations={citations} />,
    );
    const links = await screen.findAllByRole("link");
    expect(links.map((l) => l.textContent)).toEqual(["2", "1", "2"]);
    expect(links[0].getAttribute("href")).toContain("entry=0190f000-0000-7000-8000-000000000002");
    expect(screen.getByText(/\[9\]/)).toBeInTheDocument();
  });

  it("turns [M1] into a link to the memory and leaves unknown ones as text", async () => {
    renderWithRouter(
      <AnswerText
        text="Tu préfères courir le matin [M1, 2]. Et [M7]."
        citations={citations}
        memories={[{ number: 1, statement: "Préfère courir le matin." }]}
      />,
    );
    const links = await screen.findAllByRole("link");
    expect(links.map((l) => l.textContent)).toEqual(["M1", "2"]);
    expect(links[0].getAttribute("href")).toContain("/library?tab=memories");
    expect(links[0].getAttribute("title")).toBe("Préfère courir le matin.");
    expect(screen.getByText(/\[M7\]/)).toBeInTheDocument();
  });

  it("names a cited note without linking it", async () => {
    renderWithRouter(
      <AnswerText
        text="Tes notes citent Sénèque [N1, 2]. Et [N7]."
        citations={citations}
        notes={[{ number: 1, title: "On anger", path: "Ideas/On anger.md" }]}
      />,
    );
    expect(await screen.findByText("Note: On anger")).toBeInTheDocument();
    expect(screen.getByTitle("Ideas/On anger.md")).toBeInTheDocument();
    expect(screen.getAllByRole("link").map((l) => l.textContent)).toEqual(["2"]);
    expect(screen.getByText(/\[N7\]/)).toBeInTheDocument();
  });
});
