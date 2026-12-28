import { describe, expect, it } from "vitest";

import type { FactorDto } from "@/lib/ipc/bindings";

import { bandSentence, leanLabel, leanSentence, NEVER, side, TRAITS } from "./map-copy";

const factors = Object.keys(TRAITS) as FactorDto[];

describe("map copy", () => {
  it("leans only when the whole band is on one side", () => {
    expect([0, 34, 35, 50, 65, 66, 100].map(side)).toEqual([
      "low",
      "low",
      "middle",
      "middle",
      "middle",
      "high",
      "high",
    ]);
  });

  it("keeps the band inside the scale", () => {
    expect(bandSentence("extraversion", 5)).toContain("from about 0 to 20");
    expect(bandSentence("extraversion", 95)).toContain("from about 80 to 100");
  });

  it("never says a forbidden thing, at any score", () => {
    for (const f of factors) {
      for (let p = 0; p <= 100; p++) {
        const text = `${leanLabel(f, p)} ${leanSentence(f, p)} ${bandSentence(f, p)}`.toLowerCase();
        for (const word of NEVER) expect(text).not.toContain(word);
      }
    }
  });
});
