import { describe, expect, it } from "vitest";

import type { StyleProfile } from "@/lib/ipc/queries";
import { estimateReadiness, STEADY_SAMPLES, STYLE_CARDS, samplesByLabel, THIN_SAMPLES } from "./readiness";

describe("estimateReadiness", () => {
  it("has no samples and no Use at zero", () => {
    expect(estimateReadiness(0)).toEqual({ samples: 0, stage: "empty", progress: 0, canUse: false });
  });

  it("is thin below the ADR 0006 threshold", () => {
    expect(THIN_SAMPLES).toBe(5);
    const r = estimateReadiness(4);
    expect(r.stage).toBe("thin");
    expect(r.canUse).toBe(false);
    expect(r.progress).toBe(20);
  });

  it("can be used from the thin threshold on", () => {
    const r = estimateReadiness(5);
    expect(r.stage).toBe("usable");
    expect(r.canUse).toBe(true);
    expect(r.progress).toBe(25);
  });

  it("fills the bar at the steady count and caps it above", () => {
    expect(estimateReadiness(STEADY_SAMPLES)).toMatchObject({ stage: "steady", progress: 100 });
    expect(estimateReadiness(43)).toMatchObject({ samples: 43, stage: "steady", progress: 100 });
  });

  it("ignores impossible counts", () => {
    expect(estimateReadiness(-3)).toMatchObject({ samples: 0, stage: "empty" });
  });
});

describe("cards", () => {
  it("map to distinct existing labels", () => {
    const labels = STYLE_CARDS.map((c) => c.label);
    expect(labels).toEqual(["text_messages", "professional", "essays", "social"]);
    expect(new Set(labels).size).toBe(labels.length);
  });

  it("read sample counts from the profiles", () => {
    const profile = (label: StyleProfile["label"], samples: number) =>
      ({ label, samples, words: 0, sentences: 0, thin: samples < 5, observations: [] }) as StyleProfile;
    expect(samplesByLabel([profile("social", 43), profile("text_messages", 24)])).toEqual({
      social: 43,
      text_messages: 24,
    });
  });
});
