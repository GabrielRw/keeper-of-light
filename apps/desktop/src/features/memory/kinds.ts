import type { MemoryKindDto } from "@/lib/ipc/bindings";

/** Readable names for memory kinds (ARCHITECTURE.md §11). */
export const KIND_LABEL: Record<MemoryKindDto, string> = {
  fact: "Fact",
  experience: "Experience",
  event: "Event",
  preference: "Preference",
  opinion: "Opinion",
  value: "Value",
  decision: "Decision",
  reasoning: "Reasoning",
  idea: "Idea",
  story: "Story",
  interpretation: "Interpretation",
};

export const KINDS = Object.keys(KIND_LABEL) as MemoryKindDto[];

/** Interpretations are the model's reading between the lines: never facts. */
export const isHypothesis = (kind: MemoryKindDto) => kind === "interpretation";
