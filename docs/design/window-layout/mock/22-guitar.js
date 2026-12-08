// The mock of the window, 22: the guitar fx and the pedal board proposed in #guitar: their rows, their pictures, the board
// as a built-in that holds pedals, three states to jump to.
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

// ---------- the pedal board: a built-in that holds a chain of built-ins, drawn as pedals ----------
// A pedal: the built-in it is, on or not, and its two or three main values as knobs (the rest are in its panel below).
const KNOBS = { Overdrive: ['Drive', 'Tone', 'Level'], Distortion: ['Drive', 'Tone', 'Level'], Fuzz: ['Fuzz', 'Tone', 'Level'], Chorus: ['Rate', 'Depth', 'Mix'],
  Flanger: ['Rate', 'Depth', 'Feedback'], Phaser: ['Rate', 'Depth', 'Feedback'], Vibrato: ['Rate', 'Depth'], Tremolo: ['Rate', 'Depth'], Wah: ['Pedal', 'Peak'],
  Octaver: ['Sub 1', 'Dry', 'Up 1'], Synth: ['Cutoff', 'Envelope', 'Dry'], Amp: ['Gain', 'Bass', 'Mid', 'Treble'], Cab: ['Blend', 'High cut'], 'Tape echo': ['Time', 'Feedback', 'Mix'],
  Spring: ['Decay', 'Drip', 'Mix'], Compressor: ['Threshold', 'Ratio'], Gate: ['Threshold'], Tuner: [] };
const knobVal = (n, k) => ((BUILTIN_PARAMS[n] || []).find(r => r[0] === k) || [k, '', .5])[2];
const BOARD0 = () => ['Tuner', 'Gate', 'Wah', 'Compressor', 'Overdrive', 'Fuzz', 'Octaver', 'Phaser', 'Chorus', 'Amp', 'Cab', 'Tape echo', 'Spring']
  .map(n => ({ n, on: !['Fuzz', 'Octaver', 'Phaser', 'Wah'].includes(n) }));
function pedalTile(t, i, f, p, k) {
  const sort = GSORT[p.n] || '', col = `var(--t${GCOL[sort] ?? 2})`, wide = p.n === 'Amp' ? ' amp' : p.n === 'Cab' ? ' cab' : '';
  const knobs = (KNOBS[p.n] || []).map(kn => `<span class="pk" style="--a:${Math.round(knobVal(p.n, kn) * 75)}%" ${tip(`${kn} — drag up or down; double-click to reset`, '', 'fx.set_params')}><i></i><small>${kn}</small></span>`).join('');
  const face = p.n === 'Amp' ? `<div class="grille amp"><b>${f.nam ? 'Plexi crunch.nam' : 'Moody Crunch'}</b></div>` : p.n === 'Cab' ? '<div class="grille"></div>' : p.n === 'Tuner' ? '<div class="pdisp">E</div>' : '';
  return `<div class="pedal${wide}${p.on ? '' : ' off'}${f.sel === k ? ' sel' : ''}" style="--pc:${col}" data-act="pedalsel" data-t="${t.id}" data-v="${i}:${k}" ${tip(`${p.n} — click to show its rows below; drag to move it on the board`, '', 'fx.board.select')}>
    <span class="led"></span><span class="pn">${esc(p.n)}</span>${face}<span class="pks">${knobs}</span>
    <button class="foot" data-act="pedalfoot" data-t="${t.id}" data-v="${i}:${k}" ${tip(p.on ? 'Switch off (bypass this pedal)' : 'Switch on', '', 'fx.board.toggle')}></button></div>`;
}
function boardInner(t, i) {
  const f = t.fx[i]; f.pedals = f.pedals || BOARD0(); if (f.sel == null) f.sel = 4;
  const sel = f.pedals[f.sel], fake = { id: t.id, fx: [{ ...sel, n: sel.n, nam: f.nam }] };
  const tiles = f.pedals.map((p, k) => pedalTile(t, i, f, p, k)).join('');
  return `<div class="board"><span class="jack">In<small>mono</small></span><div class="cable"></div>${tiles}
      <div class="pedal add" data-act="toast" data-v="Asks for a built-in in the palette, filtered to the board's sorts" ${tip('Add a pedal', '', 'fx.board.add')}>+</div><span class="jack">Out<small>stereo</small></span></div>
    <div class="bsel"><div class="bsh"><b>${esc(sel.n)}</b><span class="k">${GSORT[sel.n] || 'built-in'} · pedal ${f.sel + 1} of ${f.pedals.length}</span><span class="sp"></span>
      <span class="k">${sel.on ? 'on' : '<span style="color:var(--accent)">off</span>'} · ⌘-click a footswitch to hear it alone</span></div>
      <div class="bpanel">${withNam(f.nam, () => builtinInnerBeforeGuitar(fake, 0))}</div></div>`;
}
const builtinInnerBeforeGuitar = builtinInner;
// a .nam file on the amp names itself in the Model row
function withNam(nam, fn) { if (!nam) return fn(); const keep = BUILTIN_PARAMS.Amp; BUILTIN_PARAMS.Amp = keep.map(r => r[0] === 'Model' ? ['Model', 'Plexi crunch.nam', 1] : r); try { return fn(); } finally { BUILTIN_PARAMS.Amp = keep; } }
builtinInner = (t, i) => t.fx[i].n === 'Pedal board' ? boardInner(t, i) : builtinInnerBeforeGuitar(t, i); // eslint-disable-line no-func-assign
const BOARD_W = 1160; // builtinWidth is a const: the board's window takes its width here
const drawPlugWinBefore = drawPlugWin;
drawPlugWin = p => { drawPlugWinBefore(p); const t = byId(p.t), f = p.v !== 'inst' && t.fx[p.v]; if (f && f.n === 'Pedal board') { const d = win.lastElementChild; d.classList.add('boardwin'); d.style.width = BOARD_W + 'px'; } }; // eslint-disable-line no-func-assign

const pedalOf = v => { const [i, k] = v.split(':').map(Number); return [i, k]; };
ACT2.pedalsel = (v, tid) => { const [i, k] = pedalOf(v), f = byId(tid).fx[i]; f.sel = k; S.msg = `${f.pedals[k].n}: its rows under the board`; render(); };
ACT2.pedalfoot = (v, tid, el, e) => { e && e.stopPropagation(); const [i, k] = pedalOf(v), f = byId(tid).fx[i], p = f.pedals[k];
  if (e && e.metaKey) { f.pedals.forEach((q, j) => { q.on = j === k || q.n === 'Amp' || q.n === 'Cab' || q.n === 'Tuner'; }); S.msg = `${p.n} alone, with the amp and cab (one undo step)`; }
  else { p.on = !p.on; S.msg = `${p.on ? 'Switched on' : 'Switched off'} ${p.n} on the board (one undo step)`; }
  f.sel = k; render(); };

// ---------- three states to jump to, on Guitar Left ----------
const GL_CHAIN = byId('gl').fx, GR_CHAIN = byId('gr').fx;
for (const k of Object.keys(DEMOS)) { const d = DEMOS[k]; DEMOS[k] = () => { byId('gl').fx = GL_CHAIN; byId('gr').fx = GR_CHAIN; d(); }; }
function guitarDemo(tid, fx) {
  calm(); byId(tid).fx = fx; S.sel = new Set([tid]); S.pathSel = new Set([tid]); S.lower = false; S.plugwins = []; S.detail = null;
}
DEMOS.board = () => { byId('gl').fx = GL_CHAIN; byId('gr').fx = GR_CHAIN;
  guitarDemo('gl', [{ n: 'Pedal board', on: true, pedals: BOARD0(), sel: 4 }]); openPlug('gl', 0); S.plugwins[0].x = 56; S.plugwins[0].y = 92;
  S.msg = 'The pedal board on Guitar Left: click a pedal for its rows, its footswitch to switch it, ⌘ on a footswitch to hear it alone'; };
DEMOS.boardnam = () => { DEMOS.board(); const f = byId('gl').fx[0]; f.nam = true; f.sel = f.pedals.findIndex(p => p.n === 'Amp');
  S.msg = 'A .nam capture dropped on the amp: the board plays it, the tone stack after it'; };
const gfx = names => names.map(n => ({ n, on: true }));
DEMOS.gfx1 = () => { byId('gl').fx = GL_CHAIN; byId('gr').fx = GR_CHAIN; guitarDemo('gr', gfx(['Overdrive', 'Fuzz', 'Chorus', 'Tremolo']));
  ['gr'].forEach(() => [0, 1, 2, 3].forEach(i => openPlug('gr', i))); S.plugwins.forEach((p, k) => { p.x = 40 + k * 244; p.y = 96 + (k % 2) * 26; });
  S.msg = 'Each pedal is a built-in of its own too, on any chain: four on Guitar Right'; };
DEMOS.gfx2 = () => { byId('gl').fx = GL_CHAIN; byId('gr').fx = GR_CHAIN; guitarDemo('gr', gfx(['Octaver', 'Synth', 'Wah', 'Phaser']));
  [0, 1, 2, 3].forEach(i => openPlug('gr', i)); S.plugwins.forEach((p, k) => { p.x = 40 + k * 244; p.y = 96 + (k % 2) * 26; });
  S.msg = 'Pitch, synth, wah and phaser on Guitar Right'; };
