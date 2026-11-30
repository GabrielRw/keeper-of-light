// Dictation (ADR 0013): microphone → 16 kHz mono PCM, and putting the
// transcript into the draft. Audio stays in memory and is dropped after the
// local transcriber has it; nothing is saved.

/** The transcriber's only sample rate. */
export const DICTATION_RATE = 16_000;
/** One recording is at most five minutes (the backend refuses longer). */
export const MAX_DICTATION_MS = 5 * 60 * 1000;

/**
 * Resample mono audio to 16 kHz. Downsampling averages each output sample's
 * span of input (a box filter: enough anti-aliasing for speech); other rates
 * interpolate linearly.
 */
export function resampleTo16k(input: Float32Array, rate: number): Float32Array {
  if (rate === DICTATION_RATE) return input;
  const ratio = rate / DICTATION_RATE;
  const out = new Float32Array(Math.floor(input.length / ratio));
  for (let i = 0; i < out.length; i++) {
    if (ratio > 1) {
      const from = Math.floor(i * ratio);
      const to = Math.min(input.length, Math.floor((i + 1) * ratio));
      let sum = 0;
      for (let j = from; j < to; j++) sum += input[j];
      out[i] = to > from ? sum / (to - from) : 0;
    } else {
      const x = i * ratio;
      const j = Math.floor(x);
      const next = input[Math.min(j + 1, input.length - 1)];
      out[i] = input[j] + (next - input[j]) * (x - j);
    }
  }
  return out;
}

/** Float samples in [-1, 1] → signed 16-bit little-endian PCM, as base64. */
export function pcm16Base64(samples: Float32Array): string {
  const bytes = new Uint8Array(samples.length * 2);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < samples.length; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(i * 2, s < 0 ? s * 0x8000 : s * 0x7fff, true);
  }
  let binary = "";
  const CHUNK = 0x8000;
  for (let i = 0; i < bytes.length; i += CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  }
  return btoa(binary);
}

/**
 * Put dictated text into the draft where the cursor is (replacing a
 * selection), with a space on either side when it would touch a word.
 * Returns the new draft and where the cursor goes (after the insertion).
 */
export function insertDictation(
  draft: string,
  start: number,
  end: number,
  text: string,
): { value: string; caret: number } {
  const before = draft.slice(0, start);
  const after = draft.slice(end);
  const lead = before.length > 0 && !/\s$/.test(before) ? " " : "";
  const trail = after.length > 0 && !/^[\s.,;:!?)]/.test(after) ? " " : "";
  const piece = `${lead}${text}${trail}`;
  return { value: before + piece + after, caret: before.length + lead.length + text.length };
}

export type Recording = {
  /** Stop and return the clip at 16 kHz. */
  stop: () => Promise<Float32Array>;
  /** Stop and throw the audio away. */
  cancel: () => void;
};

/**
 * Start capturing the microphone. Asks macOS for permission the first time.
 * Echo cancellation and noise suppression are on; they help a laptop mic.
 */
export async function startRecording(): Promise<Recording> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true },
  });
  // Asking for 16 kHz lets WebKit resample; if it can't, resampleTo16k does.
  let ctx: AudioContext;
  try {
    ctx = new AudioContext({ sampleRate: DICTATION_RATE });
  } catch {
    ctx = new AudioContext();
  }
  const chunks: Float32Array[] = [];
  let node: AudioWorkletNode;
  try {
    await ctx.audioWorklet.addModule("/pcm-capture.worklet.js");
    node = new AudioWorkletNode(ctx, "pcm-capture");
  } catch (e) {
    for (const t of stream.getTracks()) t.stop();
    void ctx.close();
    throw e;
  }
  node.port.onmessage = (e: MessageEvent<Float32Array>) => chunks.push(e.data);
  const source = ctx.createMediaStreamSource(stream);
  source.connect(node);

  const release = () => {
    node.port.onmessage = null;
    source.disconnect();
    node.disconnect();
    for (const t of stream.getTracks()) t.stop();
    void ctx.close();
  };

  return {
    stop: async () => {
      const rate = ctx.sampleRate;
      release();
      const length = chunks.reduce((n, c) => n + c.length, 0);
      const all = new Float32Array(length);
      let at = 0;
      for (const c of chunks) {
        all.set(c, at);
        at += c.length;
      }
      chunks.length = 0;
      return resampleTo16k(all, rate);
    },
    cancel: () => {
      release();
      chunks.length = 0;
    },
  };
}
