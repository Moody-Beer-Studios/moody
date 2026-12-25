// The sound: the piece as Moody's Piano rendered it, and the same Piano live for whoever plays along.
import { clamp } from './geom.js';
const GAIN = 10 ** (16 / 20), FIRST = 3.0;                                 // both as loud; where the file's first note is
export async function load(name, onBytes) {
  const inl = globalThis.JAZZ_FILES?.[name]; if (inl) return Uint8Array.from(atob(inl), (c) => c.charCodeAt(0)).buffer;
  const r = await fetch(name); if (!r.ok) throw new Error(`${name}: ${r.status}`); const rd = r.body.getReader(), parts = []; let n = 0;
  for (;;) { const { done, value } = await rd.read(); if (done) break; parts.push(value); n += value.length; onBytes?.(n); }
  const out = new Uint8Array(n); let at = 0; for (const p of parts) { out.set(p, at); at += p.length; } return out.buffer;
}
export class Sound {
  constructor(files, score) { this.files = files; this.score = score; this.playing = false; this.at = 0; this.rate = 1; this.level = [0, 0]; this.live = null; this.trim = 0; this.queue = []; }
  /** Call from a click or a key: browsers let no page sound before one. */
  wake() {
    if (this.ctx) { if (this.ctx.state !== 'running') this.ctx.resume(); return this.ready; }
    const c = this.ctx = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: 'interactive' }); c.resume();
    const out = this.out = c.createGain(), lim = c.createDynamicsCompressor(); out.gain.value = GAIN; lim.threshold.value = -5; lim.knee.value = 5; lim.ratio.value = 8; lim.attack.value = 0.004; lim.release.value = 0.2; out.connect(lim); lim.connect(c.destination);
    const sp = c.createChannelSplitter(2); out.connect(sp); this.an = [0, 1].map((i) => { const a = c.createAnalyser(); a.fftSize = 1024; sp.connect(a, i); return a; }); this.buf = new Float32Array(1024);
    this.ready = Promise.all([
      this.files.mp3.then((b) => c.decodeAudioData(b.slice(0))).then((b) => { this.buffer = b; const x = b.getChannelData(0), r = b.sampleRate; let i = 0; while (i < x.length && Math.abs(x[i]) < 0.0004) i++;   // some decoders keep the encoder's padding: line the first note up
        const d = i / r - (FIRST + 0.004); this.trim = Math.abs(d) < 0.12 ? d : 0; }),
      this.files.wasm.then(async (bytes) => { const src = globalThis.JAZZ_FILES?.['js/worklet.js'], url = src ? `data:text/javascript;base64,${src}` : new URL('js/worklet.js', document.baseURI).href; await c.audioWorklet.addModule(url);
        const small = /iPhone|iPad|Android/.test(navigator.userAgent) || (navigator.maxTouchPoints > 1 && /Mac/.test(navigator.platform)); const n = new AudioWorkletNode(c, 'jazz-piano', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { bytes, ceiling: small ? 6000 : 0 } });
        n.connect(out); this.live = n; for (const m of this.queue) n.port.postMessage(m); this.queue = []; }).catch((e) => { this.failed = e; console.warn('live piano:', e); }),
    ]); return this.ready;
  }
  midi(s, a, b) { this.wake(); if (this.live) this.live.port.postMessage([s, a, b]); else if (!this.failed) this.queue.push([s, a, b]); }
  get secs() { return this.score.secs; }
  /** Where the piece is, as heard now. */
  now() {
    if (!this.playing) return this.at; const c = this.ctx, late = c.outputLatency || c.baseLatency || 0;
    // The audio clock goes in steps and its delay wavers: run on the page's clock and lean towards the audio's.
    const heard = this.from + (c.currentTime - late - this.t0) * this.rate, p = performance.now() / 1000, on = this.run === null ? heard : this.run + (p - this.ran) * this.rate;
    this.run = Math.abs(heard - on) > 0.12 ? heard : Math.max(this.run ?? heard, on + (heard - on) * 0.04); this.ran = p; return clamp(this.run, 0, this.secs);
  }
  async play(from = this.at) { await this.wake(); if (this.want === false) return; this.stopSource(); const s = this.src = this.ctx.createBufferSource(); s.buffer = this.buffer; s.playbackRate.value = this.rate; s.connect(this.out); this.from = from; this.t0 = this.ctx.currentTime + 0.05; s.start(this.t0, Math.max(0, from + this.trim)); this.run = null; this.playing = true; }
  stopSource() { if (this.src) { try { this.src.stop(); } catch {} this.src.disconnect(); this.src = null; } }
  pause() { this.at = this.now(); this.playing = false; this.stopSource(); }
  seek(t) { t = clamp(t, 0, this.secs); if (this.playing) this.play(t); this.at = t; }
  setRate(r) { const t = this.now(); this.rate = r; if (this.playing) this.play(t); }
  measure() { if (!this.an) return this.level; this.an.forEach((a, i) => { a.getFloatTimeDomainData(this.buf); let e = 0; for (const v of this.buf) e += v * v; const db = 10 * Math.log10(e / 1024 + 1e-9); this.level[i] = clamp((db + 44) / 36); }); return this.level; }
}
