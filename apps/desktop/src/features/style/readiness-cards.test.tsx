import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import { ReadinessCard } from "./readiness-cards";
import { estimateReadiness, STYLE_CARDS } from "./readiness";

const [texting, linkedin] = STYLE_CARDS;

function renderCard(card: (typeof STYLE_CARDS)[number], samples: number) {
  const onEditSamples = vi.fn();
  const onUse = vi.fn();
  render(
    <TooltipProvider>
      <ReadinessCard
        {...card}
        readiness={estimateReadiness(samples)}
        onEditSamples={onEditSamples}
        onUse={onUse}
      />
    </TooltipProvider>,
  );
  return { onEditSamples, onUse };
}

describe("ReadinessCard", () => {
  it("offers Use on a style with enough samples", () => {
    const { onUse, onEditSamples } = renderCard(texting, 24);
    expect(screen.getByText("Texting")).toBeTruthy();
    expect(screen.getByText("Casual, warm and conversational voice for everyday use")).toBeTruthy();
    expect(screen.getByText(/24 approved samples · Steady/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Use" }));
    expect(onUse).toHaveBeenCalledWith("text_messages");
    fireEvent.click(screen.getByRole("button", { name: "Edit Samples" }));
    expect(onEditSamples).toHaveBeenCalledWith("text_messages");
  });

  it("hides Use on a thin style and never shows a percentage", () => {
    const { onEditSamples } = renderCard(linkedin, 2);
    expect(screen.queryByRole("button", { name: "Use" })).toBeNull();
    expect(screen.getByText(/2 approved samples · Thin/)).toBeTruthy();
    expect(screen.queryByText(/%/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Edit Samples" }));
    expect(onEditSamples).toHaveBeenCalledWith("professional");
  });

  it("explains the rule in a tooltip", async () => {
    // jsdom has no ResizeObserver; Radix measures the tooltip with it.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    renderCard(texting, 24);
    fireEvent.focus(screen.getByRole("button", { name: "How readiness is estimated" }));
    expect((await screen.findAllByText(/only a blind test says that/)).length).toBeGreaterThan(0);
    vi.unstubAllGlobals();
  });

  it("says one sample, not one samples", () => {
    renderCard(linkedin, 1);
    expect(screen.getByText(/1 approved sample ·/)).toBeTruthy();
  });
});
