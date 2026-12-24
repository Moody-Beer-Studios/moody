// The sound half of moody.js: Moody's own effect, from moody.wasm, in the browser's audio
// thread. The wasm comes as bytes in processorOptions and is compiled here synchronously, so
// the page needs no second fetch and no wasm-unsafe-eval beyond what the worklet already has.

class MoodyFx extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const { bytes, n } = options.processorOptions;
    const module = new WebAssembly.Module(bytes);
    const imports = {};
    // As moody.js's unused: wasm-bindgen's markers, never called.
    for (const { module: from, name } of WebAssembly.Module.imports(module)) {
      (imports[from] ??= {})[name] = () => { throw new Error(`moody.wasm called ${from}.${name}`); };
    }
    this.w = new WebAssembly.Instance(module, imports).exports;
    this.w.audio_init(n, sampleRate);
    this.source = 0;
    this.bypassed = false;
    this.file = null;
    this.at = 0;
    this.blocks = 0;
    this.ended = false;
    this.port.onmessage = (e) => {
      const m = e.data;
      if (m.type === 'set') this.w.set(m.id, m.value);
      else if (m.type === 'bypass') this.bypassed = m.on;
      else if (m.type === 'file') { this.file = [m.left, m.right]; this.at = 0; }
      else if (m.type === 'start') this.at = 0;
      else if (m.type === 'end') this.ended = true;
      else if (m.type === 'source') { this.source = m.source; this.at = 0; this.w.restart(); }
    };
  }

  process(_inputs, outputs) {
    if (this.ended) return false;
    const out = outputs[0];
    const n = out[0].length;
    const w = this.w;
    const left = new Float32Array(w.memory.buffer, w.left(), n);
    const right = new Float32Array(w.memory.buffer, w.right(), n);
    if (this.source === 1 && this.file) {
      // The file loops, as the drums do.
      const [l, r] = this.file;
      for (let k = 0; k < n; k++) {
        left[k] = l[this.at];
        right[k] = r[this.at];
        this.at = (this.at + 1) % l.length;
      }
    }
    w.process(n, this.source === 1 && this.file ? 1 : 0);
    // The views are made again: process may have grown the memory.
    const wet = [new Float32Array(w.memory.buffer, w.left(), n), new Float32Array(w.memory.buffer, w.right(), n)];
    const dry = [new Float32Array(w.memory.buffer, w.dry_left(), n), new Float32Array(w.memory.buffer, w.dry_right(), n)];
    const from = this.bypassed ? dry : wet;
    out[0].set(from[0]);
    if (out[1]) out[1].set(from[1]);
    // Every 8 ms or so, more often than any screen draws: at thirty times a second Cloud's grains
    // and the meters stepped visibly, against frames that came twice as often.
    if (++this.blocks % 3 === 0) {
      const values = w.readout_take();
      const ring = w.readout_ring();
      if (values || ring) {
        const all = new Float32Array(w.memory.buffer, w.readout_ptr(), values + ring);
        this.port.postMessage({ values: all.slice(0, values), ring: all.slice(values) });
      }
    }
    return true;
  }
}

registerProcessor('moody-fx', MoodyFx);
