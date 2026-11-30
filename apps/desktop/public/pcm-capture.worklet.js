// Dictation (ADR 0013): copies the microphone's first channel to the page,
// in small Float32 chunks. Nothing leaves the process; the page resamples to
// 16 kHz and sends the clip to the local transcriber. A file in public/ (not a
// blob URL) so the CSP can keep script-src 'self'.
class PcmCapture extends AudioWorkletProcessor {
  process(inputs) {
    const channel = inputs[0]?.[0];
    if (channel && channel.length > 0) this.port.postMessage(channel.slice(0));
    return true;
  }
}

registerProcessor("pcm-capture", PcmCapture);
