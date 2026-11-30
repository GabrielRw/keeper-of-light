import type { StyleLabelDto } from "@/lib/ipc/bindings";
import type { StyleProfile } from "@/lib/ipc/queries";

/**
 * How ready a writing style is, estimated from one number only: how many
 * samples the owner wrote in that context and left available for the profile
 * and examples (authorship `user`, that label, not held out as a test sample).
 * That is `StyleProfile.samples` (ADR 0006).
 *
 * This is a heuristic about the amount of evidence, not a measure of how well
 * the app writes like the owner. Only the blind test can say that (ADR 0007),
 * so no "match %" is ever derived from it.
 */

/** Below this the profile is thin (ADR 0006, `THIN_PROFILE_SAMPLES` in `pai_domain::style_profile`). */
export const THIN_SAMPLES = 5;

/**
 * Where the bar is full: enough samples that example retrieval has a real
 * choice for most topics and the profile counts stop swinging with one
 * sample. A judgment call, not a measured threshold; more samples still help.
 */
export const STEADY_SAMPLES = 20;

export type ReadinessStage = "empty" | "thin" | "usable" | "steady";

export type Readiness = {
  samples: number;
  stage: ReadinessStage;
  /** Bar fill, 0–100: samples out of `STEADY_SAMPLES`, capped. Not a match score. */
  progress: number;
  /** Enough samples to try the style (not thin). */
  canUse: boolean;
};

export function estimateReadiness(samples: number): Readiness {
  const n = Math.max(0, Math.floor(samples));
  const stage: ReadinessStage =
    n === 0 ? "empty" : n < THIN_SAMPLES ? "thin" : n < STEADY_SAMPLES ? "usable" : "steady";
  return {
    samples: n,
    stage,
    progress: Math.min(100, Math.round((n / STEADY_SAMPLES) * 100)),
    canUse: n >= THIN_SAMPLES,
  };
}

export const STAGE_TEXT: Record<ReadinessStage, string> = {
  empty: "No samples yet",
  thin: "Thin: too few samples to rely on",
  usable: "Enough to try",
  steady: "Steady",
};

/** The rule, in words, for the tooltip. */
export const READINESS_RULE = `Counts only samples you wrote in this context, minus held-out test samples. Under ${THIN_SAMPLES} the style is thin. The bar is full at ${STEADY_SAMPLES}. This measures how much writing there is, not how well drafts match you: only a blind test says that.`;

export type StyleKind = "texting" | "linkedin" | "essay" | "x";

/**
 * The four writing styles shown at the top of Style Studio, each read from one
 * existing context label. LinkedIn uses `professional` and X uses `social`, so
 * no new storage is needed; `conversations` and `other` have no card.
 */
export const STYLE_CARDS: { kind: StyleKind; title: string; description: string; label: StyleLabelDto }[] = [
  {
    kind: "texting",
    title: "Texting",
    description: "Casual, warm and conversational voice for everyday use",
    label: "text_messages",
  },
  {
    kind: "linkedin",
    title: "LinkedIn",
    description: "Professional posts, insights and industry thoughts",
    label: "professional",
  },
  {
    kind: "essay",
    title: "Essay",
    description: "Long-form, structured and thoughtful writing",
    label: "essays",
  },
  { kind: "x", title: "X", description: "Short, punchy, high-impact posts", label: "social" },
];

/** Samples per label from the profiles; a label without a profile has none. */
export function samplesByLabel(profiles: StyleProfile[]): Partial<Record<StyleLabelDto, number>> {
  return Object.fromEntries(profiles.map((p) => [p.label, p.samples]));
}

/** The style's name on its card ("Texting"), else the context label's text. */
export function styleName(label: StyleLabelDto, labelText: string): string {
  return STYLE_CARDS.find((c) => c.label === label)?.title ?? labelText;
}
