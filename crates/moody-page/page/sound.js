// Moody's sound: plays what the engine left in its ring (moody_engine::page), which it keeps a
// little ahead, and leaves what the microphone hears for it. The worklet has Moody's memory and
// runs none of its code.

// As `Capture` has them: its pieces, the frames of each, and a piece's length in numbers.
const PIECES = 64, FRAMES = 128, PIECE = 2 + 2 * FRAMES;

registerProcessor('moody-sound', class extends AudioWorkletProcessor {
  constructor({ processorOptions: { memory, ring, frames, capture } }) {
    super();
    this.counts = new Int32Array(memory.buffer, ring, 4); // written, read, short, latency
    this.samples = new Float32Array(memory.buffer, ring + 16, frames * 2);
    this.frames = frames;
    this.began = false;
    this.capture = new Int32Array(memory.buffer, capture, 5 + PIECES * PIECE); // wanted, refused, latency, written, read
    this.heard = new Float32Array(memory.buffer, capture, 5 + PIECES * PIECE);
  }

  process([input], [out]) {
    const n = out[0].length, read = Atomics.load(this.counts, 1);
    if (input.length) this.hear(input, read);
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

  // In pieces of at most FRAMES, each with the frame of the ring it was heard at.
  hear(input, read) {
    const left = input[0], right = input[1] ?? left;
    for (let from = 0; from < left.length; from += FRAMES) {
      const written = Atomics.load(this.capture, 3);
      if (((written - Atomics.load(this.capture, 4)) | 0) >= PIECES) return;
      const at = 5 + ((written >>> 0) % PIECES) * PIECE, n = Math.min(FRAMES, left.length - from);
      this.capture[at] = (read + from) | 0;
      this.capture[at + 1] = n;
      for (let k = 0; k < n; k++) {
        this.heard[at + 2 + 2 * k] = left[from + k];
        this.heard[at + 3 + 2 * k] = right[from + k];
      }
      Atomics.store(this.capture, 3, (written + 1) | 0);
    }
  }
});
