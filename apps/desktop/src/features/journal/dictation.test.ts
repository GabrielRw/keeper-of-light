import { describe, expect, it } from "vitest";

import { insertDictation, pcm16Base64, resampleTo16k } from "./dictation";

describe("insertDictation", () => {
  it("fills an empty draft", () => {
    expect(insertDictation("", 0, 0, "I went out.")).toEqual({ value: "I went out.", caret: 11 });
  });

  it("adds a space after existing words", () => {
    expect(insertDictation("Today", 5, 5, "I went out.")).toEqual({
      value: "Today I went out.",
      caret: 17,
    });
  });

  it("inserts at the cursor with spaces on both sides", () => {
    const r = insertDictation("Morning.Evening.", 8, 8, "Noon.");
    expect(r.value).toBe("Morning. Noon. Evening.");
    expect(r.caret).toBe(14);
  });

  it("replaces a selection and keeps punctuation tight", () => {
    expect(insertDictation("I saw XXX.", 6, 9, "Anna").value).toBe("I saw Anna.");
  });
});

describe("resampleTo16k", () => {
  it("leaves 16 kHz alone", () => {
    const a = new Float32Array([0.1, 0.2]);
    expect(resampleTo16k(a, 16_000)).toBe(a);
  });

  it("downsamples 48 kHz by averaging", () => {
    const a = new Float32Array([0, 0.3, 0.6, 1, 1, 1]);
    const out = resampleTo16k(a, 48_000);
    expect(out.length).toBe(2);
    expect(out[0]).toBeCloseTo(0.3);
    expect(out[1]).toBeCloseTo(1);
  });

  it("gives one second for one second", () => {
    expect(resampleTo16k(new Float32Array(44_100), 44_100).length).toBe(16_000);
  });
});

describe("pcm16Base64", () => {
  it("encodes little-endian 16-bit samples, clamped", () => {
    const b64 = pcm16Base64(new Float32Array([0, 1, -1, 2]));
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const view = new DataView(bytes.buffer);
    expect([0, 1, 2, 3].map((i) => view.getInt16(i * 2, true))).toEqual([0, 32767, -32768, 32767]);
  });
});
