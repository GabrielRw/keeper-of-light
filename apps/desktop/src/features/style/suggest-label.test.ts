import { describe, expect, it } from "vitest";

import { suggestLabel } from "./suggest-label";

const label = (path: string | null, text = "Hello") => suggestLabel(path, text)?.label ?? null;

describe("suggestLabel", () => {
  it("reads the file name first, then the nearest folder", () => {
    expect(label("exports/linkedin/launch.md")).toBe("professional");
    expect(suggestLabel("exports/linkedin/launch.md", "Hi")?.reason).toBe("from the folder “linkedin”");
    expect(label("notes/tweets-2024.txt")).toBe("social");
    expect(label("X/thread.md")).toBe("social");
    expect(label("blog/2023/on-walking.md")).toBe("essays");
    expect(label("WhatsApp Chat with Sam.txt")).toBe("text_messages");
    expect(suggestLabel("essays/cover-letter.md", "Hi")?.reason).toBe("from the file name");
    expect(label("essays/cover-letter.md")).toBe("professional");
  });

  it("does not read words inside other words", () => {
    expect(label("textbook/notes.md")).toBeNull();
    expect(label("max/plan.md")).toBeNull();
  });

  it("falls back to the text: hashtags, chat logs and long essays", () => {
    expect(label(null, "Shipped it today #buildinpublic")).toBe("social");
    expect(label(null, `${"A longer thought about hiring. ".repeat(20)}\n\n#leadership`)).toBe(
      "professional",
    );
    expect(label(null, "Sam: are you coming?\nMe: yes, 10 min\nSam: great")).toBe("text_messages");
    const essay = Array.from({ length: 5 }, () => "A paragraph of thought. ".repeat(40)).join("\n\n");
    expect(label(null, essay)).toBe("essays");
  });

  it("suggests nothing for short plain text (a text or a post on X?)", () => {
    expect(label(null, "running late, sorry!")).toBeNull();
    expect(label("notes/idea.md", "Short and punchy.")).toBeNull();
  });
});
