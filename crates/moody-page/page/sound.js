// Moody's sound: plays what the engine left in its ring (moody_engine::page), which it keeps a
// little ahead. The worklet has Moody's memory and runs none of its code.

registerProcessor('moody-sound', class extends AudioWorkletProcessor {
  constructor({ processorOptions: { memory, ring, frames } }) {
    super();
    this.counts = new Int32Array(memory.buffer, ring, 4); // written, read, short, latency
    this.samples = new Float32Array(memory.buffer, ring + 16, frames * 2);
    this.frames = frames;
    this.began = false;
  }

  process(_, [out]) {
    const n = out[0].length, read = Atomics.load(this.counts, 1);
    if (((Atomics.load(this.counts, 0) - read) | 0) < n) {
      // Before the engine first plays there is nothing to miss.
      if (this.began) Atomics.add(this.counts, 2, 1);
      this.began = false;
      return true;
    }
    this.began = true;
    for (let k = 0; k < n; k++) {
      const at = (((read + k) >>> 0) % this.frames) * 2;
      out[0][k] = this.samples[at];
      if (out[1]) out[1][k] = this.samples[at + 1];
    }
    Atomics.store(this.counts, 1, (read + n) | 0);
    return true;
  }
});
