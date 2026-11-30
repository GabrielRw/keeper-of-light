import { describe, expect, it } from "vitest";

import { sections } from "./nav";

describe("navigation", () => {
  it("has the product surfaces in order", () => {
    expect(sections.map((s) => s.title)).toEqual([
      "Today",
      "Calendar",
      "Library",
      "Style Studio",
      "My agents",
      "Settings",
      "Plugin store",
    ]);
  });

  it("uses unique routes and shortcuts", () => {
    expect(new Set(sections.map((s) => s.to)).size).toBe(sections.length);
    expect(new Set(sections.map((s) => s.shortcut)).size).toBe(sections.length);
  });
});

describe("sidebar groups", () => {
  it("only links rows to routes that exist; planned ones are marked soon", async () => {
    const { groups } = await import("./nav");
    const routes = new Set(sections.map((s) => s.to));
    for (const g of groups)
      for (const item of g.items) expect(item.soon === true || routes.has(item.to as never)).toBe(true);
    expect(groups.map((g) => g.label)).toEqual(["Workspace", "Training", "Plugins"]);
    // My agents appears once, under Plugins.
    const agents = groups.flatMap((g) => g.items.filter((i) => i.title === "My agents").map(() => g.label));
    expect(agents).toEqual(["Plugins"]);
  });
});
