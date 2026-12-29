class Pcm16Worklet extends AudioWorkletProcessor {
  constructor() {
    super();
    this.targetRate = 16000;
    this.chunkSamples = 1600; // 100ms
    this.buffer = new Int16Array(this.chunkSamples);
    this.offset = 0;
    this.srcPos = 0;
  }

  process(inputs) {
    const input = inputs[0];
    if (!input || !input[0] || input[0].length === 0) return true;

    const ch = input[0];
    const ratio = sampleRate / this.targetRate;

    while (this.srcPos < ch.length) {
      const idx = Math.floor(this.srcPos);
      const frac = this.srcPos - idx;
      const s0 = ch[idx];
      const s1 = idx + 1 < ch.length ? ch[idx + 1] : s0;
      const sample = Math.max(-1, Math.min(1, s0 + (s1 - s0) * frac));
      this.buffer[this.offset++] = sample < 0 ? sample * 0x8000 : sample * 0x7fff;

      if (this.offset >= this.chunkSamples) {
        const out = this.buffer.buffer.slice(0);
        this.port.postMessage(out, [out]);
        this.offset = 0;
      }
      this.srcPos += ratio;
    }

    this.srcPos -= ch.length;
    return true;
  }
}

registerProcessor('pcm16-worklet', Pcm16Worklet);
