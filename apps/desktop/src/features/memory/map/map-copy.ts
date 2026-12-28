/**
 * Every sentence of the Map, from fixed templates over the questionnaire's
 * score (ADR 0021). No model writes or chooses anything here. Words the Map
 * must never use are listed in NEVER and checked by the tests.
 */

import type { FactorDto } from "@/lib/ipc/bindings";

export const NEVER = [
  "you are",
  "more than you think",
  "really",
  "actually",
  "deep down",
  "your personality",
  "the data shows",
  "percentile",
  "than most",
  "improved",
  "worse",
  "introvert",
  "extravert",
];

/** IPIP-50 names, with neutral words for each end. */
export const TRAITS: Record<FactorDto, { name: string; low: string; high: string }> = {
  extraversion: { name: "Extraversion", low: "Reserved", high: "Outgoing" },
  agreeableness: { name: "Agreeableness", low: "Direct", high: "Accommodating" },
  conscientiousness: { name: "Conscientiousness", low: "Flexible", high: "Organized" },
  stability: { name: "Emotional stability", low: "Sensitive", high: "Steady" },
  intellect: { name: "Intellect / imagination", low: "Familiar", high: "Exploring" },
};

/** Answer labels, 1 to 5. */
export const ANSWERS = [
  "Very inaccurate",
  "Moderately inaccurate",
  "Neither",
  "Moderately accurate",
  "Very accurate",
];

/** Half-width of the band, percent of maximum (ten items, alpha about .8). */
export const BAND = 15;

export type Side = "low" | "middle" | "high";

/** Which end the answers lean to, only when the whole band is on one side. */
export function side(percent: number): Side {
  return percent - BAND > 50 ? "high" : percent + BAND < 50 ? "low" : "middle";
}

export function leanLabel(factor: FactorDto, percent: number): string {
  const s = side(percent);
  return s === "middle" ? "Around the middle" : `Leans ${TRAITS[factor][s].toLowerCase()}`;
}

/** "Your answers lean reserved." */
export function leanSentence(factor: FactorDto, percent: number): string {
  const { low, high } = TRAITS[factor];
  const s = side(percent);
  return s === "middle"
    ? `Your answers sit around the middle, between ${low.toLowerCase()} and ${high.toLowerCase()}.`
    : `Your answers lean ${TRAITS[factor][s].toLowerCase()}.`;
}

/** Where the band is, and what it is not. */
export function bandSentence(factor: FactorDto, percent: number): string {
  const { low, high } = TRAITS[factor];
  const from = Math.max(0, percent - BAND);
  const to = Math.min(100, percent + BAND);
  return `From 0 (${low.toLowerCase()}) to 100 (${high.toLowerCase()}), your ten answers come to ${percent}. Another day could give anything from about ${from} to ${to}. It is not a comparison with other people.`;
}
