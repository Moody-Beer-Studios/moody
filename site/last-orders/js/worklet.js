// Moody's Piano (moody-dsp, version 2) in the browser's audio thread. The wasm comes as bytes and is compiled here.
class JazzPiano extends AudioWorkletProcessor {
  constructor(o) {
    super();
    const { bytes, ceiling } = o.processorOptions, mod = new WebAssembly.Module(bytes), imports = {};
    for (const { module: from, name } of WebAssembly.Module.imports(mod)) (imports[from] ??= {})[name] = () => 0;
    this.w = new WebAssembly.Instance(mod, imports).exports; this.w.init(sampleRate, ceiling);
    this.port.onmessage = ({ data: [s, a, b] }) => this.w.midi(s, a, b);
    this.port.postMessage('ready');
  }
  process(_, [out]) {
    const w = this.w, n = out[0].length; w.process(n);
    out[0].set(new Float32Array(w.memory.buffer, w.left(), n)); out[1]?.set(new Float32Array(w.memory.buffer, w.right(), n)); return true;
  }
}
registerProcessor('jazz-piano', JazzPiano);
