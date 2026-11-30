import { Search01Icon } from "@hugeicons/core-free-icons";
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Icon } from "@/components/icon";

describe("Icon", () => {
  it("renders a decorative Hugeicons svg that keeps its classes", () => {
    const { container } = render(<Icon icon={Search01Icon} className="size-4 text-muted-foreground" />);
    const svg = container.querySelector("svg");
    expect(svg).not.toBeNull();
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg).toHaveClass("size-4", "text-muted-foreground");
    expect(svg?.querySelector("path")).toHaveAttribute("stroke-width", "2");
  });

  it("is exposed to assistive tech when labelled", () => {
    render(<Icon icon={Search01Icon} role="img" aria-label="Search" />);
    expect(screen.getByRole("img", { name: "Search" })).not.toHaveAttribute("aria-hidden");
  });
});
