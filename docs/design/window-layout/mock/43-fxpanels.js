// The mock of the window, 43: every effect's settings gone over (#fxpanels). A choice is chosen, not stepped through: two to
// four short ones stand side by side, more open a list; a note is picked from a grid. A time is one row, a note or its own;
// the two cuts are one bar with two ends; a row that does nothing now is not there. The EQ shows the band you hold. Only
// slots with `nx` are drawn this way, so the other cards' windows stay as they are.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.plugwin.bi .pbody:has(.nxp) { max-height: 560px; }
.nxr { height: 28px; margin: 0 -5px; padding: 0 5px; border-radius: 4px; position: relative; font-size: 11px; color: var(--dim); }
.nxr:hover { background: var(--btnh); } .nxr:hover .nm { color: var(--text); }
.nxr .l { height: 20px; display: flex; align-items: center; gap: 6px; } .nxr .l .nm { white-space: nowrap; }
.nxr .v { margin-left: auto; font: 10.5px var(--f-mono); color: var(--text); white-space: nowrap; }
.nxr .g { position: absolute; left: 5px; right: 5px; top: 19px; height: 4px; border-radius: 2px; background: var(--groove); }
.nxr .g i { position: absolute; top: 0; bottom: 0; border-radius: 2px; background: var(--text); } .nxr .g u { position: absolute; top: -2px; width: 1px; height: 8px; background: var(--faint); }
.nxr .g b { position: absolute; top: -3px; width: 4px; height: 10px; margin-left: -2px; border-radius: 2px; background: var(--text); }
.nxr[data-nx] { cursor: ew-resize; touch-action: none; } .nxr.held .g i, .nxr.held .g b.on { background: var(--accent); } .nxr.held .v { color: var(--accent); }
.nxseg { margin-left: auto; display: inline-flex; gap: 2px; } .nxseg.t { margin-left: 2px; }
.win .nxseg button, .win .nxdrop, .win .nxsw { height: 17px; padding: 0 7px; border-radius: 4px; background: var(--btn); color: var(--dim); font: 10.5px var(--f-ui); cursor: pointer; white-space: nowrap; }
.win .nxseg.t button { padding: 0 5px; }
.win .nxseg button:hover, .win .nxdrop:hover, .win .nxsw:hover { background: var(--btnp); color: var(--text); }
.win .nxseg button.on, .win .nxsw.on { background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--accent); }
.win .nxdrop { margin-left: auto; color: var(--text); display: inline-flex; align-items: center; gap: 4px; padding-right: 4px; } .nxdrop svg { opacity: .6; } .nxr .sub { font: 10px var(--f-mono); color: var(--faint); margin-left: auto; } .nxr .sub + .nxdrop { margin-left: 0 !important; }
.win .nxbig { width: 100%; height: 24px; margin: 6px 0 2px; border-radius: 5px; background: var(--btn); color: var(--text); font: 600 11px var(--f-ui); cursor: pointer; }
.win .nxbig:hover { background: var(--btnp); } .win .nxbig.on { background: var(--accent); color: var(--onink); }
.nxp > .bipic { margin-bottom: 4px; }
.nxlist { padding: 5px; min-width: 150px; outline: none; } .nxlist .r { height: 24px; display: flex; align-items: center; gap: 7px; padding: 0 9px 0 4px; border-radius: 4px; cursor: pointer; font-size: 12px; white-space: nowrap; color: var(--text); }
.nxlist .r .c { width: 12px; color: var(--accent); } .nxlist .r.hi { background: var(--btn); } .nxlist hr { border: 0; border-top: 1px solid var(--line); margin: 4px 2px; } .nxlist .r svg { flex: none; } .nxlist .hd { padding: 3px 8px 4px; font-size: 11px; color: var(--faint); }
.nxlist .grid { display: grid; grid-template-columns: repeat(3, 62px); gap: 2px; } .nxlist .grid .hd { text-align: center; padding: 2px 0; } .nxlist .grid .r { justify-content: center; padding: 0; font: 11px var(--f-mono); } .nxlist .grid .r.now { color: var(--accent); }
.nxbands { display: grid; grid-template-columns: repeat(6, 1fr); gap: 3px; margin: 2px 0 5px; }
.win .nxbands button { height: 24px; border-radius: 5px; display: flex; align-items: center; justify-content: center; gap: 5px; background: var(--btn); cursor: pointer; } .win .nxbands button.on { background: var(--btnp); box-shadow: inset 0 -2px var(--c); } .win .nxbands button.off { opacity: .55; }
.nxbands b { width: 14px; height: 14px; border-radius: 50%; display: grid; place-items: center; font-size: 9px; background: var(--c); color: var(--bg); } .nxbands .off b { background: none; color: var(--c); box-shadow: inset 0 0 0 1px var(--c); }
.nxline { height: 26px; display: flex; align-items: center; gap: 7px; font-size: 11px; color: var(--text); } .win .nxline .pw { width: 18px; height: 18px; display: grid; place-items: center; cursor: pointer; } .nxline .dot { width: 9px; height: 9px; }
.nx3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0 16px; } .nxr.no { visibility: hidden; }
.nxtag { cursor: pointer; } .nxtag rect { fill: var(--raise); stroke: var(--line); } .nxtag:hover rect { fill: var(--btn); } .bipic .nxtag text { fill: var(--text); font: 500 10px var(--f-ui); pointer-events: auto; }
</style>`);

// ---------- what a value is, in words ----------
const NXU = { dp: v => `${v.toFixed(1)} dB`, db: v => `${v > 0 ? '+' : v < 0 ? '−' : ''}${Math.abs(v).toFixed(1)} dB`, pc: v => `${v < 0 ? '−' : ''}${Math.abs(Math.round(v))} %`, ms: v => v >= 1000 ? `${(v / 1000).toFixed(2)} s` : `${v < 10 ? v.toFixed(1) : Math.round(v)} ms`,
  s: v => `${v.toFixed(1)} s`, hz: v => v >= 1000 ? `${(v / 1000).toFixed(v >= 10000 ? 1 : 2)} kHz` : `${v < 10 ? v.toFixed(2) : Math.round(v)} Hz`, ra: v => `${v.toFixed(1)}:1`, q: v => v.toFixed(2), rate: v => `${Math.round(v)}/s` };
const NXLOG = new Set(['ms', 's', 'hz', 'ra', 'q', 'rate']);
const nxPos = (r, v) => clamp(NXLOG.has(r.u) && r.lo > 0 ? Math.log(v / r.lo) / Math.log(r.hi / r.lo) : (v - r.lo) / (r.hi - r.lo), 0, 1);
const nxVal = (r, p) => { p = clamp(p, 0, 1); return NXLOG.has(r.u) && r.lo > 0 ? r.lo * (r.hi / r.lo) ** p : r.lo + p * (r.hi - r.lo); };
const NOTE_Q = { '1/1': 4, '1/2': 2, '1/4 D': 1.5, '1/4': 1, '1/4 T': 2 / 3, '1/8 D': .75, '1/8': .5, '1/8 T': 1 / 3, '1/16 D': .375, '1/16': .25, '1/16 T': 1 / 6, '1/32': .125, '1/32 T': 1 / 12, '1/64': .0625 };
const noteMs = n => NOTE_Q[n] * 60000 / S.bpm;

// ---------- the rows ----------
const bar = (k, n, u, lo, hi, d, more = {}) => ({ t: 'bar', k, n, u, lo, hi, d, ...more });
const opts = (k, n, o, d = 0, more = {}) => ({ t: o.length <= 4 && o.join('').length <= 24 ? 'seg' : 'drop', k, n, o, d, ...more }); // side by side where they fit, else a list
const sw = (k, n, d = 0) => ({ t: 'sw', k, n, d });
const time = (n, note, own, lo, hi, u = 'ms', more = {}) => ({ t: 'time', k: 'note', n, d: note, own, lo, hi, u, ...more });
const cuts = (lo, hi, more = {}) => ({ t: 'cuts', k: 'cuts', n: 'Cuts', d: [lo, hi], lo: 20, hi: 20000, u: 'hz', most: 1000, least: 1000, ...more });
const mix = d => bar('mix', 'Mix', 'pc', 0, 100, d), width = (d = 100) => bar('width', 'Width', 'pc', 0, 100, d), level = d => bar('level', 'Level', 'db', -24, 12, d);
const CLEAN = bar('clean', 'Clean', 'pc', 0, 100, 0);
const CABS = ['1×12 open', '2×12 open', '4×12 closed', '2×10 tweed', 'File…'];
const PAN2 = ['Stereo', 'Ping-pong'], STRAY = ['0', '±5', '±7', '±12', 'Octaves'];
const NXFX = {
  Compressor: [bar('thr', 'Threshold', 'db', -60, 0, -18), bar('ratio', 'Ratio', 'ra', 1, 20, 4), bar('knee', 'Knee', 'dp', 0, 24, 6), bar('att', 'Attack', 'ms', .1, 200, 10), bar('rel', 'Release', 'ms', 5, 2000, 120), bar('make', 'Make-up', 'db', 0, 24, 0, { sw: 'Auto' }), cuts(20, 20000, { n: 'Listens to', one: 1, most: 500 }), opts('det', 'Detection', ['Peak', 'RMS']), mix(100)],
  Limiter: [bar('in', 'Input gain', 'db', 0, 24, 6), bar('ceil', 'Ceiling', 'db', -24, 0, -1), bar('rel', 'Release', 'ms', 1, 1000, 60)],
  Gate: [bar('thr', 'Threshold', 'db', -80, 0, -40), bar('hys', 'Hysteresis', 'dp', 0, 12, 4), bar('range', 'Range', 'db', -80, 0, -80), bar('att', 'Attack', 'ms', .05, 50, .5), bar('hold', 'Hold', 'ms', 1, 500, 30), bar('rel', 'Release', 'ms', 5, 2000, 120), cuts(20, 20000, { n: 'Listens to', most: 4000, least: 200 })],
  Saturator: [opts('shape', 'Shape', ['Tape', 'Tube', 'Hard']), bar('drive', 'Drive', 'db', 0, 36, 6), bar('tone', 'Tone', 'db', -12, 12, 0), bar('out', 'Output', 'db', -24, 12, 0, { sw: 'Auto', on: 1 }), mix(100)],
  Overdrive: [bar('drive', 'Drive', 'pc', 0, 100, 55), bar('tone', 'Tone', 'pc', 0, 100, 50), bar('tight', 'Tight', 'hz', 20, 1000, 300), CLEAN, level(0)],
  Distortion: [opts('clip', 'Clip', ['Silicon', 'LED', 'Op-amp']), bar('drive', 'Drive', 'pc', 0, 100, 70), bar('tone', 'Tone', 'pc', 0, 100, 45), bar('tight', 'Tight', 'hz', 20, 1000, 150), CLEAN, level(-3)],
  Fuzz: [bar('fuzz', 'Fuzz', 'pc', 0, 100, 80), bar('tone', 'Tone', 'pc', 0, 100, 40), bar('bias', 'Bias', 'pc', 0, 100, 100), sw('oct', 'Octave'), bar('gate', 'Gate', 'db', -90, -20, -60), CLEAN, level(-6)],
  Reverb: ['Freeze', bar('size', 'Size', 'pc', 0, 100, 50), bar('decay', 'Decay', 's', .2, 20, 2), bar('pre', 'Pre-delay', 'ms', 0, 250, 10), bar('damp', 'Damping', 'pc', 0, 100, 50), bar('mod', 'Modulation', 'pc', 0, 100, 0), cuts(100, 8000), width(), mix(30)],
  Shimmer: ['Freeze', opts('pitch', 'Pitch', ['−12 st', '+5 st', '+7 st', '+12 st', '+19 st', '+24 st'], 3), bar('shim', 'Shimmer', 'pc', 0, 100, 45), bar('size', 'Size', 'pc', 0, 100, 80), bar('decay', 'Decay', 's', .5, 30, 6), bar('damp', 'Damping', 'pc', 0, 100, 30), bar('mod', 'Modulation', 'pc', 0, 100, 40), cuts(200, 9000), width(), mix(35)],
  Plate: ['Freeze', bar('size', 'Size', 'pc', 0, 100, 70), bar('decay', 'Decay', 's', .2, 20, 1.8), bar('pre', 'Pre-delay', 'ms', 0, 250, 10), bar('damp', 'Damping', 'pc', 0, 100, 35), bar('mod', 'Modulation', 'pc', 0, 100, 25), cuts(150, 12000), width(), mix(30)],
  Spring: [opts('springs', 'Springs', ['1', '2', '3'], 2), bar('decay', 'Decay', 's', .5, 6, 2.5), bar('tens', 'Tension', 'pc', 0, 100, 50), bar('drip', 'Drip', 'pc', 0, 100, 50), cuts(150, 8000), mix(30)],
  'Gated reverb': [time('Length', null, 250, 20, 1000), bar('rel', 'Release', 'ms', 1, 200, 20), bar('thr', 'Threshold', 'db', -60, 0, -30), bar('size', 'Size', 'pc', 0, 100, 90), bar('decay', 'Decay', 's', .5, 10, 3), cuts(120, 10000), width(), mix(40)],
  'Reverse reverb': [time('Length', null, 500, 50, 2000), opts('curve', 'Curve', ['Swell', 'Even']), bar('size', 'Size', 'pc', 0, 100, 60), bar('decay', 'Decay', 's', .2, 10, 1.5), cuts(150, 12000), mix(40)],
  Convolution: [opts('resp', 'Response', ['Room', 'Hall', 'Church', 'Plate', 'Cabinet', 'File…'], 1), bar('len', 'Length', 'pc', 10, 100, 100), bar('str', 'Stretch', 'pc', 50, 150, 100), bar('pre', 'Pre-delay', 'ms', 0, 250, 0), cuts(100, 20000), width(), mix(30)],
  Cloud: ['Freeze', bar('grain', 'Grain', 'ms', 20, 500, 120), bar('dens', 'Density', 'rate', 1, 100, 20), bar('spread', 'Spread', 'ms', 50, 4000, 1500), opts('pitch', 'Pitch', STRAY), bar('fb', 'Feedback', 'pc', 0, 100, 30), bar('decay', 'Decay', 's', .5, 20, 4), bar('damp', 'Damping', 'pc', 0, 100, 40), width(), mix(35)],
  Delay: [time('Time', '1/8 D', 375, 1, 4000), { t: 'drop', k: 'right', n: 'Right side', notes: 1, same: 1, d: 'Same' }, bar('fb', 'Feedback', 'pc', 0, 95, 35), opts('mode', 'Mode', ['Stereo', 'Ping-pong', 'Mono']), cuts(20, 6000, { most: 2000 }), bar('duck', 'Duck', 'pc', 0, 100, 0), bar('diff', 'Diffuse', 'pc', 0, 100, 0), mix(25)],
  'Tape echo': [time('Time', '1/4', 500, 1, 4000), { t: 'multi', k: 'heads', n: 'Heads', o: ['1', '2', '3'], d: [1, 0, 1] }, bar('fb', 'Feedback', 'pc', 0, 120, 45), opts('char', 'Character', ['Tape', 'Analog']), bar('wow', 'Wow', 'pc', 0, 100, 25), bar('flut', 'Flutter', 'pc', 0, 100, 20), bar('drive', 'Drive', 'pc', 0, 100, 30), bar('age', 'Age', 'pc', 0, 100, 40), mix(35)],
  'Pitch delay': [time('Time', '1/8', 250, 1, 4000), opts('pitch', 'Pitch', ['−12 st', '−7 st', '−5 st', '+5 st', '+7 st', '+12 st'], 5), bar('fb', 'Feedback', 'pc', 0, 95, 55), opts('mode', 'Mode', PAN2, 1), cuts(150, 9000, { most: 2000 }), mix(30)],
  'Reverse delay': [time('Time', '1/4', 500, 20, 2000), bar('fb', 'Feedback', 'pc', 0, 95, 40), bar('smooth', 'Smooth', 'pc', 5, 50, 25), opts('mode', 'Mode', PAN2), cuts(20, 9000, { most: 2000 }), mix(40)],
  'Multi-tap': [{ t: 'drop', k: 'grid', n: 'Grid', o: ['1/32', '1/16 T', '1/16', '1/8 T', '1/8'], d: 2 }, opts('steps', 'Steps', ['8', '12', '16'], 2), bar('swing', 'Swing', 'pc', 0, 100, 0), bar('fb', 'Feedback', 'pc', 0, 95, 30), bar('spread', 'Spread', 'pc', 0, 100, 80), bar('tone', 'Tone', 'pc', -100, 100, -30), cuts(100, 7000, { most: 2000 }), mix(35)],
  'Granular delay': [time('Time', '1/8 D', 375, 20, 2000), bar('grain', 'Grain', 'ms', 10, 250, 60), bar('scat', 'Scatter', 'ms', 0, 500, 90), opts('pitch', 'Pitch', STRAY, 3), bar('rev', 'Reverse', 'pc', 0, 100, 25), bar('fb', 'Feedback', 'pc', 0, 95, 50), mix(35)],
  Stutter: ['Hold', { t: 'drop', k: 'note', n: 'Note', notes: 1, short: 1, d: '1/16' }, bar('gate', 'Gate', 'pc', 10, 100, 80), opts('fall', 'Fall', ['Off', '−¼ st', '−½ st', '−1 st', '−2 st']), bar('fade', 'Fade', 'pc', 0, 50, 0), mix(100)],
  Chorus: [time('Rate', null, .8, .05, 10, 'hz'), bar('depth', 'Depth', 'pc', 0, 100, 40), opts('voices', 'Voices', ['1', '2', '3'], 1), bar('delay', 'Delay', 'ms', 6, 30, 12), bar('tone', 'Tone', 'pc', -100, 100, 0), width(), mix(50)],
  Flanger: [time('Rate', null, .25, .02, 5, 'hz'), bar('depth', 'Depth', 'pc', 0, 100, 70), bar('manual', 'Delay', 'ms', .3, 10, 2), bar('fb', 'Feedback', 'pc', -95, 95, 60), width(), mix(50)],
  Phaser: [time('Rate', null, .5, .02, 10, 'hz'), bar('depth', 'Depth', 'pc', 0, 100, 80), opts('stages', 'Stages', ['2', '4', '6', '8', '10', '12'], 1), bar('centre', 'Centre', 'hz', 100, 4000, 800), bar('fb', 'Feedback', 'pc', 0, 95, 40), width(), mix(50)],
  Vibrato: [time('Rate', null, 5.5, .1, 12, 'hz'), bar('depth', 'Depth', 'pc', 0, 100, 30), opts('shape', 'Shape', ['Sine', 'Triangle']), bar('rise', 'Rise', 'ms', 0, 2000, 0), width(0)],
  Tremolo: [opts('mode', 'Mode', ['Volume', 'Harmonic', 'Pan']), time('Rate', '1/8', 4, .1, 20, 'hz'), bar('depth', 'Depth', 'pc', 0, 100, 70), opts('shape', 'Shape', ['Sine', 'Triangle', 'Square']), bar('rise', 'Rise', 'ms', 0, 2000, 0)],
  Amp: [opts('model', 'Model', ['Moody Clean', 'Moody Crunch', 'Moody Lead', 'Moody Bass', 'Capture…'], 1), bar('gain', 'Gain', 'pc', 0, 100, 55), bar('bass', 'Bass', 'pc', 0, 100, 50), bar('mid', 'Mid', 'pc', 0, 100, 60), bar('treb', 'Treble', 'pc', 0, 100, 55), bar('pres', 'Presence', 'pc', 0, 100, 40), bar('sag', 'Sag', 'pc', 0, 100, 30, { when: v => v.model !== 4 }), bar('out', 'Output', 'db', -24, 12, 0)],
  Cab: [opts('a', 'Cab A', CABS, 1), opts('b', 'Cab B', CABS, 2), bar('blend', 'Blend', 'pc', 0, 100, 30), cuts(80, 7000, { most: 500, least: 2000 }), mix(100)],
  Wah: [opts('mode', 'Mode', ['Pedal', 'Auto', 'Note']), bar('pedal', 'Pedal', 'pc', 0, 100, 60, { when: v => v.mode === 0 }), bar('sense', 'Sense', 'pc', 0, 100, 50, { when: v => v.mode === 1 }), bar('speed', 'Speed', 'ms', 5, 1000, 120, { when: v => v.mode === 1 }), { t: 'drop', k: 'note', n: 'Sweep', notes: 1, d: '1/4', when: v => v.mode === 2 }, { t: 'drop', k: 'range', n: 'Range', o: ['350 Hz – 2.2 kHz', '450 Hz – 1.6 kHz', '250 Hz – 3.2 kHz'], d: 0 }, bar('peak', 'Peak', 'q', 1, 15, 8), mix(100)],
  Octaver: [opts('mode', 'Plays', ['One note', 'Chords']), bar('s2', 'Sub 2', 'pc', 0, 100, 0), bar('s1', 'Sub 1', 'pc', 0, 100, 70), bar('dry', 'Dry', 'pc', 0, 100, 100), bar('up', 'Up 1', 'pc', 0, 100, 0), bar('tone', 'Tone', 'hz', 200, 5000, 1500)],
  Synth: [opts('wave', 'Wave', ['Saw', 'Square', 'Sub']), opts('oct', 'Octave', ['−2', '−1', '0', '+1'], 1), bar('glide', 'Glide', 'ms', 0, 500, 20), bar('cut', 'Cutoff', 'hz', 100, 8000, 1200), bar('res', 'Resonance', 'pc', 0, 100, 35), bar('env', 'Envelope', 'pc', 0, 100, 60), bar('rel', 'Release', 'ms', 10, 2000, 200), bar('dry', 'Dry', 'pc', 0, 100, 0), level(0)],
  Utility: [bar('gain', 'Gain', 'db', -60, 24, 0), bar('width', 'Width', 'pc', 0, 200, 100, { when: v => !v.mono }), sw('mono', 'Mono'), { t: 'multi', k: 'inv', n: 'Invert', o: ['Left', 'Right'], d: [0, 0], none: 1 }],
};
const nxDefs = n => (NXFX[n] || []).filter(r => typeof r === 'object');
const nxStart = n => { const v = {}; nxDefs(n).forEach(r => { v[r.k] = Array.isArray(r.d) ? [...r.d] : r.d; if (r.t === 'time') v.own = r.own; if (r.sw) v[r.k + 'Sw'] = r.on || 0; }); return v; };
const nxSlot = (n, set = {}) => ({ n, on: true, nx: Object.assign(n === 'EQ' ? { sel: 1, bands: EQ0() } : nxStart(n), set) });

const isAt = (at, x) => `<u style="left:${at * 100}%"></u>` + (x || '');
function nxRow(r, v, key) {
  const at = `data-key="${key}" data-k="${r.k}"`, drop = txt => `<button class="nxdrop" data-nxd="${r.k}" data-key="${key}">${esc(txt)}${ic('down', 's12')}</button>`;
  const seg = (o, on, extra = '') => `<span class="nxseg ${extra}">${o.map((n, i) => `<button class="${on(i) ? 'on' : ''}" data-nxs="${i}" ${at}>${n}</button>`).join('')}</span>`;
  if (r.t === 'bar') return `<div class="nxr" data-nx="bar" ${at}><div class="l"><span class="nm">${r.n}</span>${r.sw ? `<button class="nxsw ${v[r.k + 'Sw'] ? 'on' : ''}" data-nxw="${r.k}Sw" ${at}>${r.sw}</button>` : ''}<span class="v">${r.k === 'range' && v[r.k] <= r.lo ? '−∞ dB' : NXU[r.u](v[r.k])}</span></div><div class="g"><i style="left:0;width:${nxPos(r, v[r.k]) * 100}%"></i>${isAt(nxPos(r, r.d))}</div></div>`;
  if (r.t === 'seg') return `<div class="nxr"><div class="l"><span class="nm">${r.n}</span>${seg(r.o, i => v[r.k] === i)}</div></div>`;
  if (r.t === 'multi') return `<div class="nxr"><div class="l"><span class="nm">${r.n}</span>${seg(r.o, i => v[r.k][i])}</div></div>`;
  if (r.t === 'sw') return `<div class="nxr"><div class="l"><span class="nm">${r.n}</span><button class="nxsw ${v[r.k] ? 'on' : ''}" style="margin-left:auto" data-nxw="${r.k}" ${at}>${v[r.k] ? 'On' : 'Off'}</button></div></div>`;
  if (r.t === 'drop') return `<div class="nxr"><div class="l"><span class="nm">${r.n}</span>${drop(r.notes ? v[r.k] : r.o[v[r.k]].replace('…', ''))}</div></div>`;
  if (r.t === 'time') { const two = `<span class="nxseg t"><button class="${v.note ? 'on' : ''}" data-nxt="note" ${at} ${tip('A note of the tempo')}>♪</button><button class="${v.note ? '' : 'on'}" data-nxt="own" ${at} ${tip(r.u === 'hz' ? 'Its own rate, whatever the tempo' : 'Its own time, whatever the tempo')}>${r.u === 'hz' ? 'Hz' : 'ms'}</button></span>`, u = r.u === 'hz' ? 1000 / noteMs(v.note || '1/4') : noteMs(v.note || '1/4');
    if (v.note) return `<div class="nxr"><div class="l"><span class="nm">${r.n}</span>${two}<span class="sub">${NXU[r.u](u)}</span>${drop(v.note)}</div></div>`;
    return `<div class="nxr" data-nx="own" ${at}><div class="l"><span class="nm">${r.n}</span>${two}<span class="v">${NXU[r.u](v.own)}</span></div><div class="g"><i style="left:0;width:${nxPos(r, v.own) * 100}%"></i>${isAt(nxPos(r, r.own))}</div></div>`; }
  if (r.t === 'cuts') { const [a, b] = v.cuts, pa = nxPos(r, a), pb = nxPos(r, b), lo = a <= 20.5, hi = b >= 19900, sh = x => x >= 1000 ? (x / 1000).toFixed(1) + 'k' : Math.round(x);
    const txt = lo && hi ? 'everything' : lo ? `up to ${NXU.hz(b)}` : hi ? `from ${NXU.hz(a)}` : `${sh(a)} – ${sh(b)} Hz`;
    return `<div class="nxr" data-nx="cuts" ${at} ${tip(r.one ? 'Drag its low end: what lies under it does not count' : 'Drag either end, or between them for both')}><div class="l"><span class="nm">${r.n}</span><span class="v">${txt}</span></div><div class="g"><i style="left:${pa * 100}%;right:${(1 - pb) * 100}%"></i><b class="${NXD.end === 0 || NXD.end === 2 ? 'on' : ''}" style="left:${pa * 100}%"></b>${r.one ? '' : `<b class="${NXD.end >= 1 ? 'on' : ''}" style="left:${pb * 100}%"></b>`}</div></div>`; }
  return '';
}
const NXD = { end: null }; // the end of a cut that is held

// ---------- pictures that answer ----------
const NXPIC = {
  Compressor(W, H, v, key) { const X = d => (d + 60) / 60 * (W - 34), Y = d => H - 4 - (d + 60) / 60 * (H - 10), k = v.knee, out = x => { const o = x - v.thr; return 2 * o < -k ? x : 2 * o > k || !k ? v.thr + o / v.ratio : x + (1 / v.ratio - 1) * (o + k / 2) ** 2 / (2 * k); };
    let d = ''; for (let x = -60; x <= 0; x++) d += (d ? 'L' : 'M') + X(x).toFixed(1) + ' ' + Y(out(x)).toFixed(1); const now = -9, gr = out(now) - now;
    return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="0" y1="${Y(-60)}" x2="${X(0)}" y2="${Y(0)}" stroke-dasharray="2 3"/><line x1="${X(v.thr)}" x2="${X(v.thr)}" y1="4" y2="${H - 4}" stroke="var(--accent)" stroke-dasharray="2 3" opacity=".6"/><path d="${d}" fill="none" stroke="var(--text)" stroke-width="1.6"/>
      <circle cx="${X(now)}" cy="${Y(out(now))}" r="3" fill="var(--text)"/><text class="gt" x="6" y="12">${NXU.db(gr)}</text><rect x="${W - 16}" y="6" width="9" height="${H - 12}" rx="2" fill="var(--meterback)"/><rect x="${W - 16}" y="6" width="9" height="${clamp(-gr / 24, 0, 1) * (H - 12)}" rx="2" fill="var(--accent)"/>
      <g class="h" data-nxh="thr" data-key="${key}" ${tip('Threshold: drag sideways')}><rect x="${X(v.thr) - 8}" y="0" width="16" height="${H}" fill="transparent"/><circle cx="${X(v.thr)}" cy="${Y(out(v.thr))}" r="5" fill="var(--accent)"/></g><g class="h" data-nxh="ratio" data-key="${key}" ${tip('Ratio: drag up or down')}><circle cx="${X(0) - 2}" cy="${Y(out(0))}" r="10" fill="transparent"/><circle cx="${X(0) - 2}" cy="${Y(out(0))}" r="5" fill="var(--accent)"/></g></svg>`; },
  Gate(W, H, v, key) { const r = rng(7), y = d => H - 14 - (d + 80) / 80 * (H - 20), x = k => k / 119 * W; let env = -80, g = 0, held = 0, lv = '', gl = '', op = '';
    for (let k = 0; k < 120; k++) { if ([3, 23, 31].includes(k % 40)) env = -10 - r() * 8; env = Math.max(-68 - r() * 6, env - (k % 40 > 30 ? 8 : 3.2)); if (env > v.thr) { g = 1; held = 1; } else if (env < v.thr - v.hys && --held < 0) g = Math.max(0, g - .3);
      lv += `L${x(k).toFixed(1)} ${y(env).toFixed(1)}`; gl += (k ? 'L' : 'M') + `${x(k).toFixed(1)} ${(6 + (1 - g) * (H - 26)).toFixed(1)}`; if (g) op += `<rect x="${x(k).toFixed(1)}" y="${H - 11}" width="${W / 119 + .6}" height="5" fill="var(--meter)" opacity="${.3 + .7 * g}"/>`; }
    return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="M0 ${H - 14}${lv}L${W} ${H - 14}Z" fill="color-mix(in srgb, var(--faint) 45%, transparent)" stroke="var(--faint)"/><path d="${gl}" fill="none" stroke="var(--text)" stroke-width="1.4"/>${op}<line x1="0" x2="${W}" y1="${y(v.thr - v.hys)}" y2="${y(v.thr - v.hys)}" stroke="var(--accent)" stroke-dasharray="2 3" opacity=".7"/>
      <g class="h" data-nxh="thr" data-key="${key}" ${tip('Threshold: drag up or down')}><rect x="0" y="${y(v.thr) - 7}" width="${W}" height="14" fill="transparent"/><line x1="0" x2="${W}" y1="${y(v.thr)}" y2="${y(v.thr)}" stroke="var(--accent)" stroke-width="1.6"/><circle cx="${W - 9}" cy="${y(v.thr)}" r="5" fill="var(--accent)"/></g></svg>`; },
  Octaver(W, H, v, key) { const n = [['s2', '−2 oct'], ['s1', '−1 oct'], ['dry', 'dry'], ['up', '+1 oct']], w = (W - 16) / 4, bot = H - 16, top = 10;
    return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${n.map(([k, t], i) => { const h = v[k] / 100 * (bot - top), x = 8 + i * w; return `<g class="h" data-nxh="${k}" data-key="${key}" ${tip('Drag up or down')}><rect x="${x + 8}" y="${top}" width="${w - 16}" height="${bot - top}" rx="2" fill="color-mix(in srgb, var(--faint) 12%, transparent)"/><rect x="${x + 8}" y="${bot - h}" width="${w - 16}" height="${h}" rx="2" fill="${k === 'dry' ? 'var(--dim)' : 'var(--accent)'}"/></g><text class="gt" x="${x + w / 2}" y="${H - 4}" text-anchor="middle">${t}</text>`; }).join('')}</svg>`; },
  Wah(W, H, v, key) { const [a, b] = [[350, 2200], [450, 1600], [250, 3200]][v.range], X = f => Math.log(f / 100) / Math.log(60) * W, p = v.mode ? .45 : v.pedal / 100, f = a * (b / a) ** p, bot = H - 14; let d = '';
    for (let x = 0; x <= W; x += 3) { const hz = 100 * 60 ** (x / W), q = Math.log2(hz / f) * v.peak * .7; d += (d ? 'L' : 'M') + x + ' ' + (bot - 14 - (bot - 30) / Math.sqrt(1 + q * q)).toFixed(1); }
    return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><rect x="${X(a)}" y="6" width="${X(b) - X(a)}" height="${bot - 6}" fill="color-mix(in srgb, var(--accent) 12%, transparent)"/><path d="${d}" fill="none" stroke="var(--accent)" stroke-width="1.6"/><text class="gt" x="6" y="13">${NXU.hz(f)}</text>${v.mode ? '' : `<g class="h" data-nxh="pedal" data-key="${key}" ${tip('The pedal: drag sideways')}><rect x="${X(a)}" y="0" width="${X(b) - X(a)}" height="${H}" fill="transparent"/><circle cx="${X(f)}" cy="16" r="5" fill="var(--accent)"/></g>`}</svg>`; },
  Limiter(W, H, v) { const gr = Math.max(0, v.in - 2 - (v.ceil + 1)); return `<svg class="bipic" viewBox="0 0 ${W} 48"><text class="gt" x="8" y="15">Gain reduction</text><text class="gt" x="${W - 8}" y="15" text-anchor="end" style="fill:var(--accent)">−${gr.toFixed(1)} dB</text><rect x="8" y="22" width="${W - 16}" height="9" rx="2" fill="var(--meterback)"/><rect x="${W - 8 - clamp(gr / 24, 0, 1) * (W - 16)}" y="22" width="${clamp(gr / 24, 0, 1) * (W - 16)}" height="9" rx="2" fill="var(--accent)"/><text class="gt" x="8" y="43">−24</text><text class="gt" x="${W - 8}" y="43" text-anchor="end">0</text></svg>`; },
};
const nxPicture = (n, v, key) => NXPIC[n] ? NXPIC[n](224, 110, v, key) : n === 'Saturator' ? saturatorPicture(224, 110) : REVERB_PICS[n] ? REVERB_PICS[n](224, 110, { n, on: true, frozen: v.big, held: v.big }) : '';

// ---------- the EQ: the band you hold ----------
const EQT = [['lc12', 'Low cut 12'], ['lc24', 'Low cut 24'], ['ls', 'Low shelf'], ['bell', 'Bell'], ['hs', 'High shelf'], ['hc12', 'High cut 12'], ['hc24', 'High cut 24'], ['notch', 'Notch']];
const EQ0 = () => [['lc24', 90, 0, .71], ['bell', 320, -7, 1], ['bell', 600, 0, 1], ['bell', 2000, 0, 1], ['bell', 4200, 6, 1.2], ['hs', 10000, 0, .71]].map(([t, f, g, q]) => ({ t, f, g, q, on: 1 }));
const eqHas = b => ['ls', 'bell', 'hs'].includes(b.t), isCut = b => /^[lh]c/.test(b.t);
function eqDb(b, hz) { if (!b.on) return 0; const x = hz / b.f, l = Math.log2(x);
  if (b.t === 'bell') return b.g * Math.exp(-(l * l) * 2 * b.q * b.q); if (b.t === 'ls') return b.g / (1 + x ** 2.6); if (b.t === 'hs') return b.g / (1 + x ** -2.6);
  if (b.t === 'notch') { const q = (x - 1 / x) * b.q; return 10 * Math.log10(Math.max(1e-4, q * q / (1 + q * q))); }
  const u = b.t[0] === 'l' ? 1 / x : x, r = q => -10 * Math.log10((1 - u * u) ** 2 + (u / q) ** 2); return /24/.test(b.t) ? r(.541) + r(1.307 * b.q / .707) : r(b.q); }
const eqTop = b => eqHas(b) ? b.g : isCut(b) ? clamp(20 * Math.log10(b.q / .7071), -12, 24) : 0; // a cut's handle stands as high as it peaks
function eqGlyph(t, c = 'currentColor') { const b = { t, f: 632, g: /^hs|ls|bell/.test(t) ? 14 : 0, q: t === 'bell' ? .8 : .71, on: 1 }; let d = ''; for (let i = 0; i <= 20; i++) d += (d ? 'L' : 'M') + i + ' ' + clamp(9 - eqDb(b, 40 * 250 ** (i / 20)) * .42, 2, 13).toFixed(1); return `<svg width="20" height="14" viewBox="0 0 20 14"><path d="${d}" fill="none" stroke="${c}" stroke-width="1.5"/></svg>`; }
const EW = 344, EH = 160, eqY = db => EH / 2 - db / 24 * (EH / 2 - 6);
function nxEq(v, key) {
  const sum = hz => v.bands.reduce((s, b) => s + eqDb(b, hz), 0), path = f => { let d = ''; for (let x = 0; x <= EW; x += 2) d += (d ? 'L' : 'M') + x + ' ' + clamp(eqY(f(xHz(x, EW))), 1, EH - 1).toFixed(1); return d; };
  const r = rng(3); let sp = `M0 ${EH}`; for (let x = 0; x <= EW; x += 3) { const u = x / EW; sp += `L${x} ${(EH - Math.max(3, (Math.sin(Math.min(1, u * 1.25) * 3.1) * 74 + r() * 26) * (1 - .3 * u))).toFixed(1)}`; } sp += `L${EW} ${EH}Z`;
  const b = v.bands[v.sel], col = k => `var(--t${k})`, hx = hzX(b.f, EW), hy = eqY(eqTop(b)), name = EQT.find(([t]) => t === b.t)[1], tw = name.length * 5.4 + 26, tx = clamp(hx - tw / 2, 3, EW - tw - 3), ty = hy > 40 && !(hy < EH / 2 && hy < 34) ? hy - 32 : hy + 14;
  const grid = [100, 1000, 10000].map(h => `<line class="gl" x1="${hzX(h, EW)}" x2="${hzX(h, EW)}" y1="0" y2="${EH}"/><text class="gt" x="${hzX(h, EW) + 3}" y="${EH - 4}">${hzText(h)}</text>`).join('') + [12, 0, -12].map(d => `<line class="gl" x1="0" x2="${EW}" y1="${eqY(d)}" y2="${eqY(d)}" ${d ? 'stroke-dasharray="2 3"' : ''}/>`).join('');
  const dots = v.bands.map((c, k) => ({ c, k })).sort((p, q) => (p.k === v.sel) - (q.k === v.sel)).map(({ c, k }) => `<g class="h" data-nxb="${k}" data-key="${key}">${k === v.sel ? `<circle cx="${hzX(c.f, EW)}" cy="${eqY(eqTop(c))}" r="10" fill="none" stroke="var(--accent)" stroke-width="1.5"/>` : ''}<circle cx="${hzX(c.f, EW)}" cy="${eqY(eqTop(c))}" r="7" fill="${c.on ? col(k) : 'var(--groove)'}" stroke="${col(k)}"/><text x="${hzX(c.f, EW)}" y="${eqY(eqTop(c)) + 3}" text-anchor="middle" ${c.on ? '' : `style="fill:${col(k)}"`}>${k + 1}</text></g>`).join('');
  const rows = [bar('f', 'Frequency', 'hz', 20, 20000, 1000), bar('g', 'Gain', 'db', -24, 24, 0), bar('q', 'Q', 'q', .1, 18, 1)];
  return `<div class="nxp"><svg class="bipic" viewBox="0 0 ${EW} ${EH}" data-nxeq="${key}">${grid}<path d="${sp}" fill="var(--faint)" opacity=".28"/><path d="${path(h => eqDb(b, h))}" fill="none" stroke="${col(v.sel)}" opacity=".7"/><path d="${path(sum)}" fill="none" stroke="var(--text)" stroke-width="1.7"/>${dots}
    <g class="nxtag" data-nxd="type" data-key="${key}" ${tip('What the band is. A right click on any handle opens the same list')}><rect x="${tx}" y="${ty}" width="${tw}" height="18" rx="4"/><text x="${tx + 7}" y="${ty + 12.5}">${name}</text><path d="M${tx + tw - 14} ${ty + 7.5}l3.5 3.5 3.5-3.5" fill="none" stroke="var(--dim)" stroke-width="1.3"/></g></svg>
    <div class="nxbands">${v.bands.map((c, k) => `<button class="${k === v.sel ? 'on' : ''} ${c.on ? '' : 'off'}" style="--c:${col(k)}" data-nxp="${k}" data-key="${key}" ${tip(`Band ${k + 1}: ${EQT.find(([t]) => t === c.t)[1]}`)}><b>${k + 1}</b>${eqGlyph(c.t)}</button>`).join('')}</div>
    <div class="nxline"><button class="pw" data-nxw="on" data-k="on" data-key="${key}" ${tip(b.on ? 'Bypass this band' : 'Turn this band on')}><i class="dot ${b.on ? '' : 'off'}"></i></button><span>Band ${v.sel + 1}</span><button class="nxdrop" data-nxd="type" data-key="${key}">${eqGlyph(b.t)}${name}${ic('down', 's12')}</button></div>
    <div class="nx3">${rows.map(r => nxRow(r, b, key).replace('class="nxr"', `class="nxr ${r.k === 'g' && !eqHas(b) ? 'no' : ''}"`)).join('')}</div></div>`;
}

// ---------- the panel, in the window it has ----------
function nxInner(t, i) { const f = t.fx[i], v = f.nx, key = `${t.id}:${i}`; if (f.n === 'EQ') return nxEq(v, key);
  const big = NXFX[f.n].find(r => typeof r === 'string');
  return `<div class="nxp">${nxPicture(f.n, v, key)}${big ? `<button class="nxbig ${v.big ? 'on' : ''}" data-nxw="big" data-key="${key}" data-k="big">${v.big ? (big === 'Hold' ? 'Holding' : 'Frozen') : big}</button>` : ''}${nxDefs(f.n).filter(r => !r.when || r.when(v)).map(r => nxRow(r, v, key)).join('')}</div>`; }
const builtinInnerBeforeNx = builtinInner;
builtinInner = (t, i) => t.fx[i] && t.fx[i].nx ? nxInner(t, i) : builtinInnerBeforeNx(t, i); // eslint-disable-line no-func-assign
const nxOf = key => { const [tid, i] = key.split(':'); return byId(tid).fx[+i]; };
const nxDraw = key => { const [tid, i] = key.split(':'); refreshBuiltin(tid, +i); };
const nxRowOf = (f, k) => f.n === 'EQ' ? { f: bar('f', 'Frequency', 'hz', 20, 20000, f.nx.bands[f.nx.sel].f), g: bar('g', 'Gain', 'db', -24, 24, 0), q: bar('q', 'Q', 'q', .1, 18, 1) }[k] : nxDefs(f.n).find(r => r.k === k);
const nxVals = f => f.n === 'EQ' ? f.nx.bands[f.nx.sel] : f.nx;

// ---------- a list: opens on the press; let go on a line, or click one. Resting on a line is heard, and seen in the picture ----------
let nxOpen = null;
function nxClose(keep) { if (!nxOpen) return; const o = nxOpen; nxOpen = null; if (!keep) o.set(o.was); o.el.remove(); nxDraw(o.key); }
function nxList(key, k, x, y, title) {
  nxClose(); closeFloats(); hideTip(); const f = nxOf(key), v = nxVals(f), type = k === 'type', r = type ? null : nxRowOf(f, k), notes = !type && (r.notes || r.t === 'time');
  const names = type ? EQT.map(([t]) => t) : notes ? [...(r.same ? ['Same'] : []), ...(r.short ? ['1/4', '1/4 T', '1/8', '1/8 T', '1/16', '1/16 T', '1/32', '1/32 T', '1/64'] : ['1/1', '1/2', '1/4', '1/4 T', '1/4 D', '1/8', '1/8 T', '1/8 D', '1/16', '1/16 T', '1/16 D', '1/32'])] : r.o.map((_, i) => i);
  const prop = type ? 't' : k, set = val => { if (v[prop] !== val) { v[prop] = val; nxDraw(key); } }, was = v[prop];
  const el = document.createElement('div'); el.className = 'pop nxlist'; el.tabIndex = -1; let hi = names.indexOf(was);
  const line = (n, i, html) => `<div class="r ${n === was ? 'now' : ''}" data-i="${i}">${html}</div>`;
  if (notes) { const cell = n => names.includes(n) ? line(n, names.indexOf(n), n) : '<span></span>';
    el.innerHTML = (r.same ? line('Same', 0, `<span class="c">${was === 'Same' ? '✓' : ''}</span>Same as the left`) + '<hr>' : '') + `<div class="grid"><span class="hd">straight</span><span class="hd">triplet</span><span class="hd">dotted</span>${['1/1', '1/2', '1/4', '1/8', '1/16', '1/32', '1/64'].filter(n => names.includes(n)).map(n => cell(n) + cell(n + ' T') + cell(n + ' D')).join('')}</div>`; }
  else el.innerHTML = (title ? `<div class="hd">${title}</div>` : '') + names.map((n, i) => (type ? '' : /…$/.test(r.o[i]) ? '<hr>' : '') + line(n, i, `<span class="c">${n === was ? '✓' : ''}</span>${type ? eqGlyph(n) + EQT[i][1] : esc(r.o[i])}`)).join('')
    + (type ? `<hr><div class="r" data-do="off"><span class="c"></span>${v.on ? 'Bypass this band' : 'Turn this band on'}</div><div class="r" data-do="reset"><span class="c"></span>Back to flat</div><hr><div class="r" data-do="midi"><span class="c"></span>Control by MIDI…</div>` : '');
  placeFloat(el, x, y); nxOpen = { el, key, set, was, at: performance.now(), moved: false };
  const mark = i => { hi = i; el.querySelectorAll('.r').forEach(l => l.classList.toggle('hi', l.dataset.i === String(i))); };
  const lineAt = e => { const l = document.elementFromPoint(e.clientX, e.clientY); return l && el.contains(l) ? l.closest('.r') : null; };
  const take = l => { if (!l) return; if (l.dataset.do) { set(was); nxClose(true); if (l.dataset.do === 'midi') return nlLearn(key, nlBand(f, f.nx.sel)); if (l.dataset.do === 'off') v.on = v.on ? 0 : 1; else Object.assign(v, { g: 0, q: v.t === 'bell' ? 1 : .71 }); nxDraw(key); return; }
    const n = names[+l.dataset.i]; set(n); nxClose(true); setMsg(`${f.n}: ${type ? EQT[+l.dataset.i][1] : `${r.n} ${notes ? n : r.o[n].replace('…', ', chosen with the system’s dialog')}`}`); };
  mark(hi);
  nxOpen.move = e => { const l = lineAt(e); if (l) { nxOpen.moved = true; mark(l.dataset.i ?? -1); set(l.dataset.i === undefined ? was : names[+l.dataset.i]); } };
  nxOpen.up = e => { if (nxOpen && nxOpen.moved && performance.now() - nxOpen.at > 220) take(lineAt(e)); };
  el.addEventListener('pointerdown', e => { e.stopPropagation(); e.preventDefault(); take(e.target.closest('.r')); });
  el.addEventListener('click', e => e.stopPropagation());
  el.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') nxClose(); else if (e.key === 'Enter') nxClose(true); else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); mark(clamp(hi + (e.key === 'ArrowDown' ? 1 : -1), 0, names.length - 1)); set(names[hi]); } else return; if (!nxOpen) focusWin(); });
  setTimeout(() => el.focus({ preventScroll: true }), 0);
}
const nxAnchor = (el, key, k) => { const w = win.getBoundingClientRect(), r = el.getBoundingClientRect(), sc = w.width / win.offsetWidth || 1; nxList(key, k, (r.left - w.left) / sc, (r.bottom - w.top) / sc + 3); };
window.addEventListener('pointermove', e => { if (nxOpen) nxOpen.move(e); });
window.addEventListener('pointerup', e => { if (nxOpen) nxOpen.up(e); });

// ---------- presses and drags ----------
let nxHeld = null, nxLast = null;
win.addEventListener('pointerdown', e => {
  if (nxOpen && !nxOpen.el.contains(e.target)) { nxClose(); if (!e.target.closest('[data-key]')) return; }
  const at = e.target.isConnected ? e.target : document.elementFromPoint(e.clientX, e.clientY); if (!at) return; // the list that closed drew the rows anew
  const el = at.closest('[data-nxd], [data-nxs], [data-nxt], [data-nxw], [data-nxp], [data-nxb], [data-nxh], [data-nx]'); if (!el || e.button) return;
  e.stopPropagation(); e.preventDefault(); hideTip(); const d = el.dataset, key = d.key, f = nxOf(key), v = nxVals(f), r = d.k && nxRowOf(f, d.k);
  const p = S.plugwins.findIndex(q => q.key === key); if (p >= 0 && p < S.plugwins.length - 1) { const w = el.closest('.plugwin'); if (w) w.style.zIndex = 26; win.querySelectorAll('.plugwin').forEach(o => { if (o !== w) o.style.zIndex = 25; }); }
  if (d.nxd) return nxAnchor(el, key, d.nxd);
  if (d.nxs) { if (r.t === 'multi') { const a = [...v[r.k]]; a[+d.nxs] = a[+d.nxs] ? 0 : 1; if (r.none || a.some(Boolean)) v[r.k] = a; else setMsg('One head plays at least'); } else v[r.k] = +d.nxs; return nxDraw(key); }
  if (d.nxt) { if (d.nxt === 'own' && v.note) { v.own = clamp(r.u === 'hz' ? 1000 / noteMs(v.note) : noteMs(v.note), r.lo, r.hi); v.note = null; } // it goes on as it was: the note's time, or the note nearest to the time
    else if (d.nxt === 'note' && !v.note) { const ms = r.u === 'hz' ? 1000 / v.own : v.own; v.note = Object.keys(NOTE_Q).filter(n => !/32 T|64/.test(n)).sort((a, b) => Math.abs(Math.log(noteMs(a) / ms)) - Math.abs(Math.log(noteMs(b) / ms)))[0]; } return nxDraw(key); }
  if (d.nxw) { v[d.nxw] = v[d.nxw] ? 0 : 1; return nxDraw(key); }
  if (d.nxp) { f.nx.sel = +d.nxp; return nxDraw(key); }
  const two = nxLast && nxLast.id === key + (d.nxb ?? d.nxh ?? d.k) && e.timeStamp - nxLast.at < 450; nxLast = two ? null : { id: key + (d.nxb ?? d.nxh ?? d.k), at: e.timeStamp };
  if (d.nxb) { f.nx.sel = +d.nxb; const b = f.nx.bands[+d.nxb]; if (two) Object.assign(b, { g: 0, q: b.t === 'bell' ? 1 : .71 }); else nxHeld = { kind: 'band', key, b, x: e.clientX, y: e.clientY, f0: b.f, g0: b.g, q0: b.q, box: el.closest('svg').getBoundingClientRect() };
    // a finger has no right click: held still, it opens the list
    const h = nxHeld; if (h && e.pointerType === 'touch') setTimeout(() => { if (nxHeld === h && !h.moved) { nxHeld = null; const w = win.getBoundingClientRect(), sc = w.width / win.offsetWidth || 1; nxList(key, 'type', (h.x - w.left) / sc + 8, (h.y - w.top) / sc + 8); } }, 500);
    return nxDraw(key); }
  if (d.nxh) { const row = nxRowOf(f, d.nxh); if (two) { v[d.nxh] = row.d; return nxDraw(key); } nxHeld = { kind: 'pic', key, k: d.nxh, row, v, x: e.clientX, y: e.clientY, v0: v[d.nxh], thr0: v.thr, box: el.closest('svg').getBoundingClientRect(), n: f.n }; return; }
  const g = el.querySelector('.g').getBoundingClientRect();
  if (d.nx === 'cuts') { const p0 = (e.clientX - g.left) / g.width, [a, b] = v.cuts.map(c => nxPos(r, c)); // between the ends, 16 points from both, the press takes both, where they have room to move; else the nearest
    const lim = [Math.max(0, nxPos(r, r.least) - (b - a)), Math.min(1 - (b - a), nxPos(r, r.most))], both = !r.one && (p0 - a) * g.width > 16 && (b - p0) * g.width > 16 && lim[1] - lim[0] > .01;
    const end = both ? 2 : r.one || Math.abs(p0 - a) < Math.abs(p0 - b) ? 0 : 1; if (two) { v.cuts = [...r.d]; return nxDraw(key); } nxHeld = { kind: 'cuts', key, v, r, end, lim, wide: b - a, x: e.clientX, w: g.width, p0: end === 1 ? b : a }; }
  else { const prop = d.nx === 'own' ? 'own' : r.k; if (two) { v[prop] = d.nx === 'own' ? r.own : r.d; return nxDraw(key); } nxHeld = { kind: 'bar', key, v, r, prop, x: e.clientX, w: g.width, p0: nxPos(r, v[prop]) }; }
  NXD.end = nxHeld.kind === 'cuts' ? nxHeld.end : null; nxMark();
}, true);
const nxMark = () => { const h = nxHeld; if (h && h.r) win.querySelectorAll(`.nxr[data-nx][data-key="${h.key}"][data-k="${h.r.k}"]`).forEach(l => l.classList.add('held')); };
window.addEventListener('pointermove', e => { const h = nxHeld; if (!h) return; const fine = e.shiftKey ? .1 : 1, dx = (e.clientX - h.x) * fine, dy = (e.clientY - h.y) * fine; if (Math.abs(dx) + Math.abs(dy || 0) > 2) h.moved = true; if (!h.moved) return;
  if (h.kind === 'bar') h.v[h.prop] = nxVal(h.r, h.p0 + dx / h.w);
  else if (h.kind === 'cuts' && h.end === 2) { const x = clamp(h.p0 + dx / h.w, h.lim[0], h.lim[1]); h.v.cuts = [nxVal(h.r, x), nxVal(h.r, x + h.wide)]; } // as wide as it was
  else if (h.kind === 'cuts') { const x = nxVal(h.r, h.p0 + dx / h.w), c = [...h.v.cuts]; c[h.end] = h.end ? clamp(x, h.r.least, 20000) : clamp(x, 20, h.r.most); if (c[0] < c[1]) h.v.cuts = c; }
  else if (h.kind === 'band') { const b = h.b, s = EW / h.box.width; if (e.altKey) b.q = clamp(h.q0 * 2 ** (-dy / 50), .1, 18); else { b.f = clamp(xHz(hzX(h.f0, EW) + dx * s, EW), 20, 20000); const db = -dy * s / (EH / 2 - 6) * 24; if (eqHas(b)) b.g = clamp(h.g0 + db, -24, 24); else if (isCut(b)) b.q = clamp(h.q0 * 10 ** (db / 20), .3, 11); } }
  else { const u = dx / h.box.width, w = -dy / h.box.height, lim = (x, r) => clamp(x, r.lo, r.hi);
    if (h.n === 'Compressor' && h.k === 'thr') h.v.thr = lim(h.v0 + u * 224 / 190 * 60, h.row); else if (h.k === 'ratio') { const out = clamp(h.thr0 - h.thr0 / h.v0 + w * 66, h.thr0 * .999, 0); h.v.ratio = lim(-h.thr0 / Math.max(.01, out - h.thr0), h.row); }
    else if (h.k === 'thr') h.v.thr = lim(h.v0 + w * 98, h.row); else if (h.k === 'pedal') h.v.pedal = lim(h.v0 + u * 224, h.row); else h.v[h.k] = lim(h.v0 + w * 130, h.row); }
  nxDraw(h.key); nxMark(); });
window.addEventListener('pointerup', () => { if (nxHeld) { const k = nxHeld.key; nxHeld = null; NXD.end = null; nxDraw(k); } });
win.addEventListener('wheel', e => { const h = e.target.closest('[data-nxb]'); if (!h) return; e.preventDefault(); const f = nxOf(h.dataset.key), b = f.nx.bands[+h.dataset.nxb]; b.q = clamp(b.q * 2 ** (-e.deltaY / 400), .1, 18); nxDraw(h.dataset.key); }, { passive: false });
win.addEventListener('contextmenu', e => { const h = e.target.closest('[data-nxb]'); if (!h) return; e.preventDefault(); e.stopImmediatePropagation(); const key = h.dataset.key, k = +h.dataset.nxb, w = win.getBoundingClientRect(), sc = w.width / win.offsetWidth || 1; nxOf(key).nx.sel = k; nxDraw(key); nxList(key, 'type', (e.clientX - w.left) / sc + 8, (e.clientY - w.top) / sc + 8, `Band ${k + 1}`); }, true);

// ---------- the states ----------
const NXTID = 'fx', NXCOL = 242;
function nxDemo(names, msg, then) {
  calm(); const t = byId(NXTID); t.fx = names.map(n => Array.isArray(n) ? nxSlot(...n) : nxSlot(n)); S.sel = new Set([NXTID]); S.pathSel = new Set([NXTID]); S.lower = false; S.plugwins = []; S.detail = null;
  names.forEach((_, i) => openPlug(NXTID, i)); let x = 40; S.plugwins.forEach(p => { p.x = x; p.y = 84; x += builtinWidth(t.fx[+p.v]) + 22; }); S.msg = msg; if (then) setTimeout(then, 0);
}
const nxClick = q => { const b = win.querySelector(q); if (b) nxAnchor(b, b.dataset.key, b.dataset.nxd); };
Object.assign(DEMOS, {
  fxpanels: () => nxDemo(['EQ'], 'Drag a band; right-click it, or click its name, for what it is. The rows show the band you hold', () => { const d = win.querySelector('[data-nxb="1"]'); if (!d) return; const r = d.getBoundingClientRect(); d.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + 8, clientY: r.top + 8 })); }),
  fxpeq: () => nxDemo([['EQ', { sel: 0 }]], 'A cut is dragged up and down too: that is how much it peaks at its corner'),
  fxpchoose: () => nxDemo(['Tape echo', ['Amp', { model: 2 }], 'Tremolo', 'Convolution'], 'A few choices stand side by side, one click each. More open a list: rest on a line to hear it, click to keep it', () => nxClick('[data-key="fx:1"][data-nxd="model"]')),
  fxptime: () => nxDemo(['Delay', ['Chorus', { note: null }], 'Tremolo'], 'One row for the time: ♪ follows the tempo, ms or Hz does not. The note comes from a grid', () => nxClick('[data-key="fx:0"][data-nxd="note"]')),
  fxpwah: () => nxDemo([['Wah', { mode: 0 }], ['Wah', { mode: 1 }], ['Wah', { mode: 2 }]], 'The same Wah three times: each mode shows the rows it uses'),
  fxpdyn: () => nxDemo(['Compressor', 'Gate', 'Limiter', 'Utility'], 'The yellow handles are dragged in the picture: threshold and ratio, and the gate’s line'),
  fxprev1: () => nxDemo(['Reverb', 'Plate', 'Shimmer', 'Cloud'], 'Freeze is a button of its own under the picture; both cuts are one bar with two ends; Mix is always last'),
  fxprev2: () => nxDemo(['Spring', 'Gated reverb', 'Reverse reverb', 'Convolution'], 'The other four reverbs'),
  fxpdel1: () => nxDemo(['Delay', 'Tape echo', 'Pitch delay', 'Reverse delay'], 'The Tape echo’s three heads are three buttons'),
  fxpdel2: () => nxDemo(['Multi-tap', 'Granular delay', ['Stutter', { big: 1 }]], 'Hold is the Stutter’s big button'),
  fxpmod: () => nxDemo(['Chorus', 'Flanger', 'Phaser', 'Vibrato', 'Tremolo'], 'The five that move'),
  fxpdrive: () => nxDemo(['Saturator', 'Overdrive', 'Distortion', 'Fuzz'], 'Distortion and Fuzz gain Clean, as the Overdrive has it: a bass keeps its lows'),
  fxpgtr: () => nxDemo(['Amp', 'Cab', 'Wah', 'Octaver', 'Synth'], 'The Octaver’s four levels are dragged in its picture too'),
});
