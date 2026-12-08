// The mock of the window, 22: the guitar fx and the pedal board proposed in #guitar: their rows, their pictures, the board as a
// built-in that holds a graph of fx (split and mixed anywhere, plug-ins too), five states to jump to.
'use strict';

// Each row: name, value as shown, where its bar stands (0 to 1).
const GUITAR_ROWS = {
  Overdrive: [['Drive', '55 %', .55], ['Tone', '50 %', .5], ['Tight', '300 Hz', .4], ['Clean', '0 %', 0], ['Level', '0.0 dB', .67]],
  Distortion: [['Drive', '70 %', .7], ['Tone', '45 %', .45], ['Clip', 'Silicon', 0], ['Tight', '150 Hz', .25], ['Level', '−3.0 dB', .6]],
  Fuzz: [['Fuzz', '80 %', .8], ['Tone', '40 %', .4], ['Bias', '100 %', 1], ['Octave', 'Off', 0], ['Gate', '−60 dB', .25], ['Level', '−6.0 dB', .55]],
  Chorus: [['Note', 'Off', 0], ['Rate', '0.80 Hz', .3], ['Depth', '40 %', .4], ['Voices', '2', .33], ['Delay', '12 ms', .4], ['Tone', '0 %', .5], ['Width', '100 %', 1], ['Mix', '50 %', .5]],
  Flanger: [['Note', 'Off', 0], ['Rate', '0.25 Hz', .15], ['Depth', '70 %', .7], ['Manual', '2.0 ms', .3], ['Feedback', '+60 %', .8], ['Width', '100 %', 1], ['Mix', '50 %', .5]],
  Phaser: [['Note', 'Off', 0], ['Rate', '0.50 Hz', .2], ['Depth', '80 %', .8], ['Stages', '4', .25], ['Centre', '800 Hz', .45], ['Feedback', '40 %', .4], ['Mix', '50 %', .5]],
  Vibrato: [['Note', 'Off', 0], ['Rate', '5.5 Hz', .55], ['Depth', '30 %', .3], ['Shape', 'Sine', 0], ['Rise', '0 ms', 0]],
  Tremolo: [['Note', '1/8', .45], ['Rate', '4.0 Hz', .4], ['Depth', '70 %', .7], ['Shape', 'Sine', 0], ['Mode', 'Volume', 0], ['Rise', '0 ms', 0]],
  Wah: [['Mode', 'Pedal', 0], ['Pedal', '60 %', .6], ['Range', '350 Hz – 2.2 kHz', .5], ['Peak', '8.0', .5], ['Sense', '50 %', .5], ['Speed', '120 ms', .4], ['Mix', '100 %', 1]],
  Octaver: [['Sub 2', '0 %', 0], ['Sub 1', '70 %', .7], ['Dry', '100 %', 1], ['Up 1', '0 %', 0], ['Tone', '1.50 kHz', .4], ['Mode', 'Analog', 0]],
  Synth: [['Wave', 'Saw', 0], ['Octave', '−1', .33], ['Glide', '20 ms', .2], ['Cutoff', '1.20 kHz', .45], ['Resonance', '35 %', .35], ['Envelope', '60 %', .6], ['Release', '200 ms', .4], ['Dry', '0 %', 0], ['Level', '0.0 dB', .67]],
  Amp: [['Model', 'Moody Crunch', 0], ['Gain', '55 %', .55], ['Bass', '50 %', .5], ['Mid', '60 %', .6], ['Treble', '55 %', .55], ['Presence', '40 %', .4], ['Sag', '30 %', .3], ['Output', '0.0 dB', .67]],
  Cab: [['Response A', 'Moody 2×12 open', 0], ['Response B', 'Moody 4×12 closed', 0], ['Blend', '30 %', .3], ['Low cut', '80 Hz', .1], ['High cut', '7.00 kHz', .6], ['Mix', '100 %', 1]],
};
Object.assign(BUILTIN_PARAMS, GUITAR_ROWS);
const GUITAR = Object.keys(GUITAR_ROWS);
REVERBS.push(...GUITAR); // 220 wide, as the reverbs and delays

// the sort each shows in the chooser, which also colours its pedal on the board
const GSORT = { Overdrive: 'Drive', Distortion: 'Drive', Fuzz: 'Drive', Saturator: 'Drive', Chorus: 'Modulation', Flanger: 'Modulation', Phaser: 'Modulation', Vibrato: 'Modulation', Tremolo: 'Modulation',
  Wah: 'Filter', Octaver: 'Pitch', Synth: 'Pitch', Amp: 'Amp', Cab: 'Amp', 'Tape echo': 'Delay', Delay: 'Delay', Spring: 'Reverb', Reverb: 'Reverb', Gate: 'Dynamics', Compressor: 'Dynamics', Tuner: 'Meter' };
const GCOL = { Drive: 0, Modulation: 3, Filter: 5, Pitch: 4, Amp: 2, Delay: 1, Reverb: 1, Dynamics: 2, Meter: 2 };

// a drive's curve: input against output, the part the sound uses brighter, the tone's tilt named beside it
function driveCurve(W, H, shape, label) {
  const S2 = H - 16, ox = 10, px = v => ox + (v + 1) / 2 * S2, py = v => 4 + (1 - (v + 1) / 2) * S2;
  const f = { od: v => Math.tanh(3 * v) / Math.tanh(3), dist: v => Math.max(-.85, Math.min(.85, 2.6 * v)) / .85, fuzz: v => v > 0 ? Math.min(1, 5 * v) : Math.max(-.55, 5 * v) / .55 * .7 }[shape];
  const path = (a, b) => { let s = ''; for (let i = 0; i <= 80; i++) { const v = a + (b - a) * i / 80; s += (s ? 'L' : 'M') + px(v).toFixed(1) + ' ' + py(f(v)).toFixed(1); } return s; };
  // the tone: a tilt around 1 kHz, as a small response to the right of the square
  const rx = ox + S2 + 14, rw = W - rx - 8, my = H / 2, tilt = shape === 'fuzz' ? -.5 : shape === 'od' ? .1 : -.2;
  let tone = ''; for (let i = 0; i <= 40; i++) { const u = i / 40, hump = shape === 'od' ? -10 * Math.exp(-((u - .45) ** 2) / .02) : 0; tone += (i ? 'L' : 'M') + (rx + u * rw).toFixed(1) + ' ' + (my + tilt * (u - .5) * -50 + hump).toFixed(1); }
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><rect x="${ox}" y="4" width="${S2}" height="${S2}" fill="none" stroke="var(--line)"/><line class="gl" x1="${ox}" y1="${4 + S2}" x2="${ox + S2}" y2="4" stroke-dasharray="2 3"/>
    <path d="${path(-1, 1)}" fill="none" stroke="var(--dim)" stroke-width="1.4"/><path d="${path(-.4, .4)}" fill="none" stroke="var(--text)" stroke-width="2"/>
    <line class="gl" x1="${rx}" x2="${rx + rw}" y1="${my}" y2="${my}" stroke-dasharray="2 3"/><path d="${tone}" fill="none" stroke="var(--accent)" stroke-width="1.6"/>
    <text class="gt" x="${rx}" y="${H - 3}">100</text><text class="gt" x="${rx + rw}" y="${H - 3}" text-anchor="end">10k</text><text class="gt" x="${rx}" y="12">tone</text>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">${label}</text></svg>`;
}
// a moving delay: each voice's time over two seconds; a flanger's comb named, a vibrato all wet
function sweepPicture(W, H, o) {
  const bot = H - 14, x = s => 8 + s / 2 * (W - 16), y = ms => bot - (ms - o.lo) / (o.hi - o.lo) * (bot - 18);
  const lines = Array.from({ length: o.voices }, (_, v) => { let d = ''; for (let i = 0; i <= 80; i++) { const s = i / 40, ph = 2 * Math.PI * o.rate * s + v * 2 * Math.PI / o.voices;
    d += (i ? 'L' : 'M') + x(s).toFixed(1) + ' ' + y(o.mid + o.depth * Math.sin(ph)).toFixed(1); } return `<path d="${d}" fill="none" stroke="var(--t${3 + v})" stroke-width="1.6" opacity="${1 - v * .2}"/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${y(o.mid)}" y2="${y(o.mid)}" stroke-dasharray="2 3"/>${lines}
    <text class="gt" x="4" y="${y(o.hi) + 3}">${o.hi} ms</text><text class="gt" x="4" y="${y(o.lo) - 2}">${o.lo} ms</text>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">${o.label}</text>${axis(W, H, '', '2 s')}</svg>`;
}
// the phaser's notches across frequency, where they are now and (faint) where the sweep takes them
function phaserPicture(W, H) {
  const bot = H - 14, lx = hz => 8 + Math.log2(hz / 40) / Math.log2(500) * (W - 16);
  const resp = (c, k) => { let d = ''; for (let i = 0; i <= 120; i++) { const hz = 40 * 500 ** (i / 120), g = [1, 2.6].reduce((a, m) => a * Math.min(1, Math.abs(Math.log2(hz / (c * m))) * 1.4 + .08), 1);
    d += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + (bot - g * (bot - 22)).toFixed(1); } return `<path d="${d}" fill="none" stroke="${k ? 'var(--faint)' : 'var(--accent)'}" stroke-width="${k ? 1 : 1.6}" ${k ? 'stroke-dasharray="2 3"' : ''}/>`; };
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${resp(300, 1)}${resp(2000, 1)}${resp(800, 0)}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">4 stages · 0.50 Hz</text>${axis(W, H, '40 Hz', '20 kHz')}</svg>`;
}
// the tremolo's gain over a bar: the shape, as deep as the depth; harmonic draws lows and highs taking turns
function tremoloPicture(W, H) {
  const bot = H - 14, x = u => 8 + u * (W - 16), y = g => bot - g * (bot - 20);
  let d = ''; for (let i = 0; i <= 160; i++) { const u = i / 160, g = 1 - .7 * (.5 + .5 * Math.sin(2 * Math.PI * 8 * u - Math.PI / 2)); d += (i ? 'L' : 'M') + x(u).toFixed(1) + ' ' + y(g).toFixed(1); }
  const beats = [0, .25, .5, .75, 1].map(u => `<line class="gl" x1="${x(u)}" x2="${x(u)}" y1="16" y2="${bot}" stroke-dasharray="${u ? '2 3' : ''}"/>`).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${beats}<path d="${d} L${x(1)} ${bot} L${x(0)} ${bot} Z" fill="color-mix(in srgb, var(--accent) 22%, transparent)" stroke="var(--accent)" stroke-width="1.4"/>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">1/8 · 70 % · Volume</text>${axis(W, H, '1', '1 bar')}</svg>`;
}
// the wah's peak: where the pedal puts it now, the range it sweeps
function wahPicture(W, H) {
  const bot = H - 14, lx = hz => 8 + Math.log2(hz / 100) / Math.log2(100) * (W - 16), y = db => bot - (db + 12) / 36 * (bot - 18);
  const peak = (c, q) => { let d = ''; for (let i = 0; i <= 100; i++) { const hz = 100 * 100 ** (i / 100), r = hz / c, g = 20 * Math.log10(1 / Math.sqrt((1 - r * r) ** 2 / (r * r) * q * q / 4 + .25) * 1.2); d += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + y(Math.max(-12, Math.min(22, g))).toFixed(1); } return d; };
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><rect x="${lx(350)}" y="16" width="${lx(2200) - lx(350)}" height="${bot - 16}" fill="color-mix(in srgb, var(--faint) 22%, transparent)"/>
    <path d="${peak(1100, 2.2)}" fill="none" stroke="var(--accent)" stroke-width="1.6"/><text class="gt" x="${lx(350) + 3}" y="${bot - 3}">range</text>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">Pedal 60 % · 1.10 kHz</text>${axis(W, H, '100 Hz', '10 kHz')}</svg>`;
}
// the octaver's mix: a bar for each octave, how loud it is in what comes out
function octavePicture(W, H) {
  const bot = H - 16, parts = [['Sub 2', 0], ['Sub 1', .7], ['Dry', 1], ['Up 1', 0]], bw = (W - 40) / 4;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${bot}" y2="${bot}"/>${parts.map(([n, a], k) => { const x0 = 16 + k * (bw + 3), h = Math.max(2, a * (bot - 22));
    return `<rect x="${x0}" y="${bot - h}" width="${bw - 6}" height="${h}" rx="2" fill="${n === 'Dry' ? 'var(--dim)' : 'var(--accent)'}" opacity="${a ? 1 : .4}"/><text class="gt" x="${x0 + (bw - 6) / 2}" y="${H - 4}" text-anchor="middle">${n}</text>`; }).join('')}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">E2 → E1</text></svg>`;
}
// the synth: the note it heard (a line, in steps) and what it plays (the octave under it, gliding)
function synthPicture(W, H) {
  const bot = H - 14, x = u => 8 + u * (W - 16), y = st => bot - 4 - st * 3.2, notes = [[0, 7], [.22, 10], [.42, 12], [.6, 7], [.8, 5]];
  const step = (off, gl) => notes.map(([u, st], k) => { const u2 = k + 1 < notes.length ? notes[k + 1][0] : 1, a = x(u + (k ? gl : 0)), b = x(u2);
    return `${k ? 'L' : 'M'}${a.toFixed(1)} ${y(st + off).toFixed(1)} L${b.toFixed(1)} ${y(st + off).toFixed(1)}`; }).join(' ');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="${step(12, 0)}" fill="none" stroke="var(--dim)" stroke-width="1.4" stroke-dasharray="3 2"/><path d="${step(0, .02)}" fill="none" stroke="var(--accent)" stroke-width="2"/>
    <text class="gt" x="10" y="${y(24) + 10}">heard</text><text class="gt" x="10" y="${y(7) + 12}">plays, −1 oct</text><text class="gt" x="${W - 6}" y="12" text-anchor="end">Saw · 1.20 kHz</text>${axis(W, H, '', '2 s')}</svg>`;
}
// the amp: what it plays (its own voice or a .nam file, its name and size) over the tone stack's curve
function ampPicture(W, H, f) {
  const nam = f.nam, bot = H - 14, lx = hz => 8 + Math.log2(hz / 40) / Math.log2(400) * (W - 16);
  let d = ''; for (let i = 0; i <= 80; i++) { const hz = 40 * 400 ** (i / 80), u = Math.log2(hz / 40) / Math.log2(400), g = 3 * Math.exp(-((u - .12) ** 2) / .02) - 6 * Math.exp(-((u - .45) ** 2) / .03) + 4 * Math.exp(-((u - .78) ** 2) / .02);
    d += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + (bot - 22 - g * 2.2).toFixed(1); }
  const card = nam ? `<text x="8" y="16" style="font:600 11px var(--f-ui);fill:var(--text)">Plexi crunch.nam</text><text class="gt" x="8" y="28">neural capture · standard · 48 kHz</text>`
    : `<text x="8" y="16" style="font:600 11px var(--f-ui);fill:var(--text)">Moody Crunch</text><text class="gt" x="8" y="28">Moody's own · drop a .nam file here</text>`;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${card}<line class="gl" x1="8" x2="${W - 8}" y1="${bot - 22}" y2="${bot - 22}" stroke-dasharray="2 3"/><path d="${d}" fill="none" stroke="var(--accent)" stroke-width="1.6"/>
    <text class="gt" x="${W - 6}" y="${bot - 40}" text-anchor="end">${nam ? 'tone after the capture' : 'tone stack'}</text>${axis(W, H, 'bass', 'presence')}</svg>`;
}
// the cab: each response's curve, A full and B dashed, the blend and the cuts
function cabPicture(W, H) {
  const bot = H - 14, lx = hz => 8 + Math.log2(hz / 40) / Math.log2(500) * (W - 16), y = db => 18 + (-db / 36) * (bot - 18);
  const curve = (seed, lo, hi) => { const r = rng(seed); let d = ''; for (let i = 0; i <= 100; i++) { const hz = 40 * 500 ** (i / 100), db = -12 * Math.max(0, Math.log2(lo / hz)) - 18 * Math.max(0, Math.log2(hz / hi)) + 3 * Math.sin(i * .6) * r() + (hz > 1500 && hz < 3500 ? 3 : 0);
    d += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + y(Math.max(-36, db)).toFixed(1); } return d; };
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="${curve(3, 110, 5000)}" fill="none" stroke="var(--accent)" stroke-width="1.6"/><path d="${curve(5, 90, 4200)}" fill="none" stroke="var(--dim)" stroke-width="1.2" stroke-dasharray="3 2"/>
    <text class="gt" x="8" y="12">A 2×12 open · B 4×12 closed, 30 %</text>${axis(W, H, '40 Hz', '20 kHz')}</svg>`;
}
Object.assign(REVERB_PICS, {
  Overdrive: (W, H) => driveCurve(W, H, 'od', '55 % · mids up'),
  Distortion: (W, H) => driveCurve(W, H, 'dist', 'Silicon · 70 %'),
  Fuzz: (W, H) => driveCurve(W, H, 'fuzz', 'Bias 100 % · 80 %'),
  Chorus: (W, H) => sweepPicture(W, H, { lo: 4, hi: 20, mid: 12, depth: 4, rate: .8, voices: 2, label: '2 voices · 0.80 Hz' }),
  Flanger: (W, H) => sweepPicture(W, H, { lo: 0, hi: 8, mid: 3, depth: 2.6, rate: .25, voices: 1, label: '+60 % · 0.25 Hz' }),
  Vibrato: (W, H) => sweepPicture(W, H, { lo: 0, hi: 10, mid: 5, depth: 2, rate: 5.5, voices: 1, label: 'all wet · 5.5 Hz' }),
  Phaser: (W, H) => phaserPicture(W, H),
  Tremolo: (W, H) => tremoloPicture(W, H),
  Wah: (W, H) => wahPicture(W, H),
  Octaver: (W, H) => octavePicture(W, H),
  Synth: (W, H) => synthPicture(W, H),
  Amp: (W, H, f) => ampPicture(W, H, f),
  Cab: (W, H) => cabPicture(W, H),
});

// ---------- the pedal board: a built-in that holds a graph of fx, wired as on a modular synth ----------
// Nodes: the board's In and Out, any fx (built-in or plug-in), and Split and Mix. A cable goes from an output to an
// input; an output may feed several cables (each gets a copy), an input may take several (summed). No loops.
Object.assign(BUILTIN_PARAMS, {
  Split: [['Mode', 'Copy', 0], ['Crossover', '250 Hz', .3], ['Slope', '24 dB/oct', .5], ['Balance', '0 %', .5]],
  Mix: [['A level', '0.0 dB', .75], ['A pan', 'L 60', .2], ['B level', '−2.0 dB', .7], ['B pan', 'R 60', .8], ['B polarity', 'Normal', 0], ['Output', '0.0 dB', .75]],
});
// In and Out have rows of their own: In a gain, which channels it takes and a gate on what comes in; Out a level, width and pan
Object.assign(BUILTIN_PARAMS, {
  In: [['Gain', '+3.0 dB', .56], ['Channels', 'Mono', 0], ['Gate', 'On', 1], ['Threshold', '−58.0 dB', .3], ['Release', '80 ms', .35]],
  Out: [['Level', '−1.5 dB', .7], ['Channels', 'Stereo', 1], ['Width', '100 %', .5], ['Pan', 'C', .5]],
});
GSORT.In = 'Board'; GSORT.Out = 'Board';
REVERB_PICS.In = (W, H) => gatePicture(W, H); // what comes in over the last 3 s, the gate's threshold and when it is open
REVERB_PICS.Out = (W, H) => { const bar = (y, v, n) => `<text class="gt" x="8" y="${y + 9}">${n}</text><rect x="22" y="${y}" width="${W - 64}" height="10" rx="2" fill="var(--groove)" stroke="var(--line)"/><rect x="22" y="${y}" width="${((W - 64) * v).toFixed(1)}" height="10" rx="2" fill="var(--meter)"/>`;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${bar(30, .72, 'L')}${bar(52, .66, 'R')}<text class="gt" x="${W - 6}" y="39" text-anchor="end">−8.2</text><text class="gt" x="${W - 6}" y="61" text-anchor="end">−9.0</text><text class="gt" x="8" y="14">what leaves the board, peak dBFS</text>${axis(W, H, '−60', '0 dB')}</svg>`; };
const SPLIT_FREQ = [['Mode', 'Frequency', .33], ['Crossover', '250 Hz', .3], ['Slope', '24 dB/oct', .5], ['Balance', '0 %', .5]];
const MIX_BASS = [['A level', '0.0 dB', .75], ['A pan', 'C', .5], ['B level', '−6.0 dB', .6], ['B pan', 'C', .5], ['B polarity', 'Normal', 0], ['Output', '0.0 dB', .75]];
GSORT.Split = 'Routing'; GSORT.Mix = 'Routing'; GCOL.Routing = 2;
REVERB_PICS.Split = (W, H, f) => { // copy: both ways get all of it; frequency: the two bands crossing at the crossover
  const bot = H - 14, lx = hz => 8 + Math.log2(hz / 20) / Math.log2(1000) * (W - 16), y = db => 18 + (-db / 36) * (bot - 18), fc = 250, freq = f.mode === 'Frequency';
  if (!freq) return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${y(0)}" y2="${y(0)}"/><path d="M8 ${y(0)} L${W - 8} ${y(0)}" stroke="var(--t1)" stroke-width="2"/><path d="M8 ${y(0) + 3} L${W - 8} ${y(0) + 3}" stroke="var(--t3)" stroke-width="2"/>
    <text class="gt" x="8" y="12">Copy: A and B each get all of it</text>${axis(W, H, '20 Hz', '20 kHz')}</svg>`;
  const band = (lo) => { let d = ''; for (let i = 0; i <= 100; i++) { const hz = 20 * 1000 ** (i / 100), r = lo ? hz / fc : fc / hz, db = -10 * Math.log10(1 + r ** 8); d += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + y(Math.max(-36, db)).toFixed(1); } return d; };
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="${lx(fc)}" x2="${lx(fc)}" y1="16" y2="${bot}" stroke-dasharray="2 3"/><path d="${band(1)}" fill="none" stroke="var(--t1)" stroke-width="1.8"/><path d="${band(0)}" fill="none" stroke="var(--t3)" stroke-width="1.8"/>
    <text class="gt" x="10" y="28" style="fill:var(--t1)">A lows</text><text class="gt" x="${W - 8}" y="28" text-anchor="end" style="fill:var(--t3)">B highs</text><text class="gt" x="${W - 6}" y="12" text-anchor="end">250 Hz · 24 dB/oct</text>${axis(W, H, '20 Hz', '20 kHz')}</svg>`;
};
REVERB_PICS.Mix = (W, H, f) => { // each input's level and where it sits
  const rows = f.bass ? [['A', 0, 0], ['B', -6, 0]] : [['A', 0, -.6], ['B', -2, .6]], cx = W / 2;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="${cx}" x2="${cx}" y1="10" y2="${H - 16}" stroke-dasharray="2 3"/>${rows.map(([n, db, pan], k) => { const y0 = 24 + k * 34, w = (1 + db / 24) * (W - 60) / 2;
    return `<text class="gt" x="8" y="${y0 + 9}">${n}</text><rect x="${(cx + pan * (W - 60) / 2 - w / 2).toFixed(1)}" y="${y0}" width="${w.toFixed(1)}" height="12" rx="3" fill="var(--t${k ? 3 : 1})" opacity=".85"/><text class="gt" x="${W - 6}" y="${y0 + 9}" text-anchor="end">${db ? db.toFixed(1) : '0.0'} dB</text>`; }).join('')}
    ${axis(W, H, 'L', 'R')}</svg>`;
};

const KNOBS = { Overdrive: ['Drive', 'Tone', 'Level'], Distortion: ['Drive', 'Tone', 'Level'], Fuzz: ['Fuzz', 'Tone', 'Level'], Chorus: ['Rate', 'Depth', 'Mix'],
  Flanger: ['Rate', 'Depth', 'Feedback'], Phaser: ['Rate', 'Depth', 'Feedback'], Vibrato: ['Rate', 'Depth'], Tremolo: ['Rate', 'Depth'], Wah: ['Pedal', 'Peak'],
  Octaver: ['Sub 1', 'Dry', 'Up 1'], Synth: ['Cutoff', 'Envelope', 'Dry'], Amp: ['Gain', 'Bass', 'Mid', 'Treble'], Cab: ['Blend', 'High cut'], 'Tape echo': ['Time', 'Feedback', 'Mix'],
  Spring: ['Decay', 'Drip', 'Mix'], Compressor: ['Threshold', 'Ratio'], Gate: ['Threshold'], Tuner: [] };
const knobVal = (n, k) => ((BUILTIN_PARAMS[n] || []).find(r => r[0] === k) || [k, '', .5])[2];
const NW = 96, NH = 62, COLW = 110, R = [18, 108, 198], BOARD_H = 302;
const node = (id, n, c, r, o = {}) => ({ id, n, x: c < 0 ? 6 : 76 + c * COLW, y: R[r], on: true, ...o });
// two amps side by side, mixed, then a delay and a plug-in reverb fed from one cable and summed at Out
function GRAPH_TWO_AMPS() {
  return { nodes: [node('in', 'In', -1, 1, { kind: 'in' }), node('tu', 'Tuner', 0, 1), node('ga', 'Gate', 1, 1), node('od', 'Overdrive', 2, 1), node('sp', 'Split', 3, 1, { kind: 'split' }),
    node('a1', 'Amp', 4, 0), node('c1', 'Cab', 5, 0), node('a2', 'Amp', 4, 2, { nam: true }), node('c2', 'Cab', 5, 2), node('mx', 'Mix', 6, 1, { kind: 'mix' }),
    node('ch', 'Chorus', 7, 1, { on: false }), node('te', 'Tape echo', 8, 0), node('pl', 'Supermassive', 8, 2, { plug: true }), { id: 'out', n: 'Out', kind: 'out', x: 76 + 9 * COLW + 6, y: R[1], on: true }],
    edges: [['in', 0, 'tu', 0], ['tu', 0, 'ga', 0], ['ga', 0, 'od', 0], ['od', 0, 'sp', 0], ['sp', 0, 'a1', 0], ['sp', 1, 'a2', 0], ['a1', 0, 'c1', 0], ['a2', 0, 'c2', 0], ['c1', 0, 'mx', 0], ['c2', 0, 'mx', 1],
      ['mx', 0, 'ch', 0], ['ch', 0, 'te', 0], ['ch', 0, 'pl', 0], ['ch', 0, 'out', 0], ['te', 0, 'out', 0], ['pl', 0, 'out', 0]] };
}
// a bass split at 250 Hz: the lows compressed and clean, the highs through a fuzz and a cab, mixed back
function GRAPH_BASS() {
  return { nodes: [node('in', 'In', -1, 1, { kind: 'in' }), node('tu', 'Tuner', 0, 1), node('sp', 'Split', 1, 1, { kind: 'split', mode: 'Frequency' }),
    node('co', 'Compressor', 2, 0), node('fz', 'Fuzz', 2, 2), node('ca', 'Cab', 3, 2), node('mx', 'Mix', 4, 1, { kind: 'mix', bass: true }), node('ch', 'Chorus', 5, 1, { on: false }),
    { id: 'out', n: 'Out', kind: 'out', x: 76 + 6 * COLW, y: R[1], on: true }],
    edges: [['in', 0, 'tu', 0], ['tu', 0, 'sp', 0], ['sp', 0, 'co', 0], ['sp', 1, 'fz', 0], ['fz', 0, 'ca', 0], ['co', 0, 'mx', 0], ['ca', 0, 'mx', 1], ['mx', 0, 'ch', 0], ['ch', 0, 'out', 0]] };
}
const nIns = d => d.kind === 'mix' ? 2 : d.kind === 'in' ? 0 : 1, nOuts = d => d.kind === 'split' ? 2 : d.kind === 'out' ? 0 : 1;
const jackW = d => d.kind === 'in' || d.kind === 'out' ? 62 : d.kind === 'split' || d.kind === 'mix' ? 70 : NW;
const jackH = () => NH;
const portXY = (d, out, k) => { const h = jackH(d), n = out ? nOuts(d) : nIns(d); return [d.x + (out ? jackW(d) : 0), d.y + (n > 1 ? h * (k + 1) / (n + 1) : h / 2)]; };
const nodeOf = (g, id) => g.nodes.find(d => d.id === id);
// a stereo cable is thicker: everything after the first fx that makes it wide (here the Mix's pans and the Chorus)
function wide(g, id, seen = new Set()) { if (seen.has(id)) return false; seen.add(id); const d = nodeOf(g, id); if (['Mix', 'Chorus', 'Tape echo', 'Supermassive', 'Spring'].includes(d.n) && !(d.kind === 'mix' && d.bass)) return true;
  return g.edges.filter(e => e[2] === id).some(e => wide(g, e[0], seen)); }
function cablePath(x1, y1, x2, y2) { const dx = Math.max(30, Math.abs(x2 - x1) / 2); return `M${x1} ${y1} C${x1 + dx} ${y1} ${x2 - dx} ${y2} ${x2} ${y2}`; }
function boardNode(t, i, f, d) {
  const g = f.graph, sel = f.sel === d.id, ports = (out) => Array.from({ length: out ? nOuts(d) : nIns(d) }, (_, k) => { const [px, py] = portXY(d, out, k);
    return `<span class="bport ${out ? 'o' : 'i'}" style="left:${px - d.x - 5}px;top:${py - d.y - 5}px" data-port="${d.id}:${out ? 'o' : 'i'}:${k}" ${tip(out ? 'An output — drag to an input to wire it; it can feed several' : 'An input — drag a cable away to unplug it; several cables are summed')}></span>`; }).join('');
  if (d.kind === 'in' || d.kind === 'out') { const isIn = d.kind === 'in';
    return `<div class="bnode jackn${sel ? ' sel' : ''}" style="left:${d.x}px;top:${d.y}px;width:62px" data-node="${d.id}" ${tip(isIn ? 'In — click for its gain, channels and gate' : 'Out — click for its level, width and pan')}><span class="bn">${d.n}</span><span class="bsub">${isIn ? '+3.0 dB' : '−1.5 dB'}</span>
      <span class="jm">${isIn ? '<i style="width:62%"></i>' : '<i style="width:72%"></i><i style="width:66%"></i>'}</span>${isIn ? `<span class="jg" ${tip('The input gate: green while open')}><b></b>gate</span>` : ''}${ports(true)}${ports(false)}</div>`; }
  const sort = GSORT[d.n] || (d.plug ? 'Plug-in' : ''), col = d.plug ? 'var(--faint)' : `var(--t${GCOL[sort] ?? 2})`;
  const knobs = d.kind ? '' : d.n === 'Gate' ? `<span class="btune bdyn" ${tip('What the gate does now: open (green) or closed, and how far it is turning the sound down')}><span class="gdot"></span><em>Open</em><span class="bscale gr"><i style="width:6%"></i></span><em>−1</em></span>`
    : d.n === 'Compressor' ? `<span class="btune bdyn" ${tip('How much the compressor turns down now (gain reduction), held a moment at its most')}><em>GR</em><span class="bscale gr"><i style="width:38%"></i><u style="right:52%"></u></span><em>−4.5</em></span>`
    : d.n === 'Tuner' ? `<span class="btune" ${tip('The note it hears, always on the board: in tune within ±3 cents')}><b>E<small>2</small></b><span class="bscale"><i style="left:54%"></i></span><em>+4 ct</em></span>` : d.plug ? '<span class="plugtag">plug-in · its own window</span>' : (KNOBS[d.n] || []).slice(0, d.n === 'Amp' ? 4 : 3).map(kn => `<span class="pk" style="--a:${Math.round(knobVal(d.n, kn) * 75)}%" ${tip(`${kn} — drag up or down`, '', 'fx.set_params')}><i></i><small>${kn}</small></span>`).join('');
  const sub = d.kind === 'split' ? (d.mode || 'Copy') : d.kind === 'mix' ? 'A + B' : d.n === 'Amp' ? (d.nam ? 'Plexi crunch.nam' : 'Moody Crunch') : d.n === 'Cab' ? (d.id === 'c2' ? '4×12 closed' : d.id === 'ca' ? '1×15 bass' : '2×12 open') : '';
  return `<div class="bnode${d.kind ? ' route' : ''}${d.on ? '' : ' off'}${sel ? ' sel' : ''}${d.plug ? ' plug' : ''}" style="left:${d.x}px;top:${d.y}px;width:${jackW(d)}px;--pc:${col}" data-node="${d.id}" ${tip(`${d.n} — click for its rows below${d.plug ? ', double-click for its window' : ''}; drag to move it; drop it on a cable to put it there`, '', 'fx.board.select')}>
    <span class="bn">${esc(d.n)}</span>${d.kind ? '' : `<button class="bpow" data-act="boardpow" data-t="${t.id}" data-v="${i}:${d.id}" ${tip(d.on ? 'Switch off' : 'Switch on', '', 'fx.board.toggle')}></button>`}
    ${sub ? `<span class="bsub">${esc(sub)}</span>` : ''}<span class="pks">${knobs}</span>${ports(false)}${ports(true)}</div>`;
}
function boardInner(t, i) {
  const f = t.fx[i]; f.graph = f.graph || GRAPH_TWO_AMPS(); if (!f.sel) f.sel = 'od';
  const g = f.graph, d = nodeOf(g, f.sel) || g.nodes[1];
  const cables = g.edges.map(([a, ao, b, bi]) => { const [x1, y1] = portXY(nodeOf(g, a), true, ao), [x2, y2] = portXY(nodeOf(g, b), false, bi), hot = a === f.sel || b === f.sel, w = wide(g, a);
    return `<path d="${cablePath(x1, y1, x2, y2)}" fill="none" stroke="${hot ? 'var(--accent)' : 'var(--dim)'}" stroke-width="${w ? 3.2 : 1.6}" opacity="${hot ? 1 : .75}"/>`; }).join('');
  const temp = f.wire ? `<path d="${cablePath(f.wire.x1, f.wire.y1, f.wire.x2, f.wire.y2)}" fill="none" stroke="var(--accent)" stroke-width="2" stroke-dasharray="4 3"/>` : '';
  const fake = { id: t.id, fx: [{ n: d.n, on: d.on, nam: d.nam, mode: d.mode, bass: d.bass }] };
  const keepS = BUILTIN_PARAMS.Split, keepM = BUILTIN_PARAMS.Mix;
  if (d.mode === 'Frequency') BUILTIN_PARAMS.Split = SPLIT_FREQ; if (d.bass) BUILTIN_PARAMS.Mix = MIX_BASS;
  let panel; try { panel = d.plug ? `<div class="bplug">${esc(d.n)} is a plug-in: its own interface opens in its own window, as on a track's chain.<br><button class="sbt" data-act="toast" data-v="Opens the plug-in's own window">Open its window</button></div>`
    : pinRows(t, i, f, d, withNam(d.nam, () => builtinInnerBeforeGuitar(fake, 0))); } finally { BUILTIN_PARAMS.Split = keepS; BUILTIN_PARAMS.Mix = keepM; }
  return `<div class="bcanvas" style="height:${BOARD_H}px" data-board="${t.id}:${i}"><svg class="bcables" width="100%" height="${BOARD_H}">${cables}${temp}</svg>${g.nodes.map(n => boardNode(t, i, f, n)).join('')}
      <div class="bhint">drag a node to move it · drag from an output ● to an input to wire · <button class="sbt" data-act="toast" data-v="Adds an fx, a built-in or a plug-in, from the palette, at the free place nearest the selected node">+ Add</button> <button class="sbt" data-act="toast" data-v="Adds a Split after the selected node, with its two ways">Split</button> <button class="sbt" data-act="toast" data-v="Adds a Mix before the selected node">Mix</button></div></div>
    <div class="bsel"><div class="bsh"><b>${esc(d.n)}</b><span class="k">${d.plug ? 'plug-in' : GSORT[d.n] || 'built-in'}</span><span class="sp"></span>
      <span class="k">${d.kind === 'in' ? 'what comes into the board, before every node' : d.kind === 'out' ? 'everything wired to it, summed' : d.on ? 'on · ⌘-click its switch to hear it alone' : '<span style="color:var(--accent)">off</span>'}</span></div>
      <div class="bpanel">${panel}</div></div>`;
}
const builtinInnerBeforeGuitar = builtinInner;
// Exposed controls: values marked on the board, shown as the board's own rows wherever a built-in's panel is small (the
// mixer's detail column, later the strip). Each is [node, row, the name it shows under].
const EXPOSED0 = () => [['in', 'Gain', 'Input'], ['od', 'Drive', 'Drive'], ['od', 'On', 'Overdrive'], ['sp', 'Balance', 'Amp A ↔ B'], ['te', 'Mix', 'Echo'], ['out', 'Level', 'Level']];
const rowOf = (n, r) => (BUILTIN_PARAMS[n] || []).find(x => x[0] === r);
function pinRows(t, i, f, d, html) {
  const ex = f.exposed || (f.exposed = EXPOSED0());
  html = html.replace(/<div class="param"><span>([^<]+)<\/span>/g, (m, r) => { const on = ex.some(e => e[0] === d.id && e[1] === r);
    return `<div class="param${on ? ' exp' : ''}"><span><button class="pin" data-act="boardexp" data-t="${t.id}" data-v="${i}:${d.id}:${r}" ${tip(on ? 'Exposed: shown with the board in the mixer — click to take it back' : 'Expose: show this with the board in the mixer', '', 'fx.board.expose')}></button>${r}</span>`; });
  return html;
}
function exposedInner(t, i) {
  const f = t.fx[i]; f.graph = f.graph || GRAPH_TWO_AMPS(); const ex = f.exposed || (f.exposed = EXPOSED0()), g = f.graph;
  const rows = ex.map(([id, r, name]) => { const nd = nodeOf(g, id); if (!nd) return '';
    if (r === 'On') return `<div class="param exprow"><span>${esc(name)}</span><span class="v" style="color:${nd.on ? 'var(--meter)' : 'var(--faint)'}">${nd.on ? 'On' : 'Off'}</span><div class="g" data-drag="param"><i style="width:${nd.on ? 100 : 0}%"></i></div></div>`;
    const row = rowOf(nd.n, r) || [r, '', .5]; return `<div class="param exprow"><span>${esc(name)}<small>${esc(nd.n)} › ${esc(r)}</small></span><span class="v">${row[1]}</span><div class="g" data-drag="param"><i style="width:${row[2] * 100}%"></i></div></div>`; }).join('');
  return `<div class="exphead">${ex.length} exposed of the board's ${g.nodes.length} nodes</div>${rows}<button class="sbt expopen" data-act="plug" data-t="${t.id}" data-v="${i}">Open the board</button>`;
}
// the mixer's detail column shows a board's exposed controls; its window shows the board
let inDetail = false;
const detailHTMLBefore = detailHTML;
detailHTML = () => { inDetail = true; try { return detailHTMLBefore(); } finally { inDetail = false; } }; // eslint-disable-line no-func-assign
// a .nam file on the amp names itself in the Model row
function withNam(nam, fn) { if (!nam) return fn(); const keep = BUILTIN_PARAMS.Amp; BUILTIN_PARAMS.Amp = keep.map(r => r[0] === 'Model' ? ['Model', 'Plexi crunch.nam', 1] : r); try { return fn(); } finally { BUILTIN_PARAMS.Amp = keep; } }
builtinInner = (t, i) => t.fx[i].n === 'Pedal board' ? (inDetail ? exposedInner(t, i) : boardInner(t, i)) : builtinInnerBeforeGuitar(t, i); // eslint-disable-line no-func-assign
const BOARD_W = 1180; // builtinWidth is a const: the board's window takes its width here
const drawPlugWinBefore = drawPlugWin;
drawPlugWin = p => { drawPlugWinBefore(p); const t = byId(p.t), f = p.v !== 'inst' && t.fx[p.v]; if (f && f.n === 'Pedal board') { const d = win.lastElementChild; d.classList.add('boardwin'); d.style.width = BOARD_W + 'px'; } }; // eslint-disable-line no-func-assign

ACT2.boardexp = (v, tid) => { const [i, id, r] = v.split(':'), f = byId(tid).fx[+i], ex = f.exposed, k = ex.findIndex(e => e[0] === id && e[1] === r);
  if (k >= 0) { ex.splice(k, 1); S.msg = `${r} is no longer exposed`; } else { ex.push([id, r, r]); S.msg = `${nodeOf(f.graph, id).n} › ${r} exposed: it shows with the board in the mixer`; } render(); };
ACT2.boardpow = (v, tid, el, e) => { e && e.stopPropagation(); const [i, id] = v.split(':'), f = byId(tid).fx[+i], g = f.graph, d = nodeOf(g, id);
  if (e && e.metaKey) { g.nodes.forEach(n => { if (!n.kind) n.on = n.id === id || ['Amp', 'Cab', 'Tuner'].includes(n.n); }); S.msg = `${d.n} alone, with the amps, cabs and tuner (one undo step)`; }
  else { d.on = !d.on; S.msg = `${d.on ? 'Switched on' : 'Switched off'} ${d.n} on the board (one undo step)`; }
  f.sel = id; render(); };

// dragging on the board: a node moves (on a grid of 8), a cable is drawn from an output to an input
function reaches(g, from, to) { if (from === to) return true; return g.edges.some(e => e[0] === from && reaches(g, e[2], to)); }
let bdrag = null;
win.addEventListener('pointerdown', e => {
  const cv = e.target.closest('.bcanvas'); if (!cv || e.target.closest('button')) return;
  const [tid, i] = cv.dataset.board.split(':'), f = byId(tid).fx[+i], g = f.graph, r = cv.getBoundingClientRect(), sc = r.width / cv.offsetWidth;
  const at = ev => [(ev.clientX - r.left) / sc, (ev.clientY - r.top) / sc];
  const port = e.target.closest('[data-port]'), nd = e.target.closest('[data-node]');
  if (port) { const [id, side, k] = port.dataset.port.split(':');
    if (side === 'i') { const e0 = g.edges.findIndex(x => x[2] === id && x[3] === +k); if (e0 < 0) { e.stopPropagation(); return; } const [a, ao] = g.edges.splice(e0, 1)[0]; bdrag = { tid, i: +i, f, at, wire: { from: a, out: ao } }; }
    else bdrag = { tid, i: +i, f, at, wire: { from: id, out: +k } };
    const [x1, y1] = portXY(nodeOf(g, bdrag.wire.from), true, bdrag.wire.out); f.wire = { x1, y1, x2: x1, y2: y1 };
  } else if (nd) { const d = nodeOf(g, nd.dataset.node), [px, py] = at(e); bdrag = { tid, i: +i, f, at, node: d, dx: px - d.x, dy: py - d.y, moved: false }; }
  else return;
  e.stopPropagation(); e.preventDefault();
}, true);
window.addEventListener('pointermove', e => { if (!bdrag) return; const [px, py] = bdrag.at(e), f = bdrag.f;
  if (bdrag.wire) { f.wire.x2 = px; f.wire.y2 = py; }
  else { const d = bdrag.node, nx = Math.round((px - bdrag.dx) / 8) * 8, ny = Math.round((py - bdrag.dy) / 8) * 8; if (Math.abs(nx - d.x) + Math.abs(ny - d.y) > 4 || bdrag.moved) { bdrag.moved = true; d.x = Math.max(0, Math.min(1180 - 110, nx)); d.y = Math.max(4, Math.min(BOARD_H - 72, ny)); } }
  refreshBuiltin(bdrag.tid, bdrag.i); }, true);
window.addEventListener('pointerup', e => { if (!bdrag) return; const b = bdrag, f = b.f, g = f.graph; bdrag = null;
  if (b.wire) { f.wire = null; const el = document.elementFromPoint(e.clientX, e.clientY), port = el && el.closest('[data-port]');
    if (port) { const [id, side, k] = port.dataset.port.split(':');
      if (side === 'i' && !reaches(g, id, b.wire.from)) { g.edges.push([b.wire.from, b.wire.out, id, +k]); S.msg = `Wired ${nodeOf(g, b.wire.from).n} to ${nodeOf(g, id).n} (one undo step)`; }
      else if (side === 'i') S.msg = 'Not wired: that would make a loop'; }
    else S.msg = 'Unplugged';
  } else if (!b.moved) { f.sel = b.node.id; S.msg = `${b.node.n}: its rows under the board`; }
  render(); }, true);
win.addEventListener('dblclick', e => { const nd = e.target.closest('.bnode.plug'); if (nd) toast('Opens the plug-in’s own window'); });

// ---------- states to jump to ----------
const GL_CHAIN = byId('gl').fx, GR_CHAIN = byId('gr').fx, BASS_CHAIN = byId('bass').fx;
const resetChains = () => { byId('gl').fx = GL_CHAIN; byId('gr').fx = GR_CHAIN; byId('bass').fx = BASS_CHAIN; };
for (const k of Object.keys(DEMOS)) { const d = DEMOS[k]; DEMOS[k] = () => { resetChains(); d(); }; }
function guitarDemo(tid, fx) {
  calm(); byId(tid).fx = fx; S.sel = new Set([tid]); S.pathSel = new Set([tid]); S.lower = false; S.plugwins = []; S.detail = null;
}
DEMOS.board = () => { resetChains(); guitarDemo('gl', [{ n: 'Pedal board', on: true, graph: GRAPH_TWO_AMPS(), sel: 'od' }]); openPlug('gl', 0); S.plugwins[0].x = 40; S.plugwins[0].y = 88;
  S.msg = 'The board on Guitar Left: two amps from a Split, mixed; a delay and a plug-in reverb fed from one cable, summed at Out. Drag nodes, wire ports'; };
DEMOS.boardmix = () => { resetChains(); calm(); byId('gl').fx = [{ n: 'Pedal board', on: true, graph: GRAPH_TWO_AMPS(), sel: 'od' }, { n: 'Tuner', on: true }];
  S.sel = new Set(['gl']); S.pathSel = new Set(['gl']); S.panel = 'mixer'; S.lower = true; S.detail = { t: 'gl', i: 0 };
  S.msg = 'The board in the mixer: the detail column shows the controls exposed on it; Open the board for the rest'; };
DEMOS.boardnam = () => { DEMOS.board(); const f = byId('gl').fx[0]; f.sel = 'a2'; S.msg = 'A .nam capture dropped on the second amp; Moody’s own Crunch on the first'; };
DEMOS.boardbass = () => { resetChains(); guitarDemo('bass', [{ n: 'Pedal board', on: true, graph: GRAPH_BASS(), sel: 'sp' }]); openPlug('bass', 0); S.plugwins[0].x = 40; S.plugwins[0].y = 88;
  S.msg = 'A bass board split at 250 Hz: the lows compressed and clean, the highs fuzzed through a cab, mixed back'; };
const gfx = names => names.map(n => ({ n, on: true }));
DEMOS.gfx1 = () => { resetChains(); guitarDemo('gr', gfx(['Overdrive', 'Fuzz', 'Chorus', 'Tremolo']));
  [0, 1, 2, 3].forEach(i => openPlug('gr', i)); S.plugwins.forEach((p, k) => { p.x = 40 + k * 244; p.y = 96 + (k % 2) * 26; });
  S.msg = 'Each is a built-in of its own too, on any chain: four on Guitar Right'; };
DEMOS.gfx2 = () => { resetChains(); guitarDemo('gr', gfx(['Octaver', 'Synth', 'Wah', 'Phaser']));
  [0, 1, 2, 3].forEach(i => openPlug('gr', i)); S.plugwins.forEach((p, k) => { p.x = 40 + k * 244; p.y = 96 + (k % 2) * 26; });
  S.msg = 'Pitch, synth, wah and phaser on Guitar Right'; };
