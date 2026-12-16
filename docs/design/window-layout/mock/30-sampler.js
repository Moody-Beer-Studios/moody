// The mock of the window, 30: a Drum machine and a Sampler, Moody's own instruments that play sounds (proposal,
// #sampler). The Drum machine is 16 pads, each a row of the track's drum grid: a sound of Moody's own (a kick, a snare,
// made, not recorded, so nothing ships) or a sample dropped on it. The Sampler plays one sample over the keys. An audio
// item sliced at its transients fills a Drum machine and leaves a MIDI item that plays the slices in their order.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.plugwin.dmwin { width: 600px; } .plugwin.smwin { width: 560px; }
.win .plugwin.dmwin .pbody, .win .plugwin.smwin .pbody { height: auto; display: block; place-items: normal; background: var(--panel); color: var(--dim); text-align: left; padding: 8px 10px 10px; }
.dmgrid { display: grid; grid-template-columns: 264px 1fr; gap: 12px; }
.dmbar { display: flex; align-items: center; gap: 4px; margin-bottom: 6px; font-size: 10.5px; }
.dmbar .grow { flex: 1; } .dmbar .sbt { height: 20px; }
.dmpads { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; }
.dmpad { position: relative; height: 56px; border-radius: 5px; background: var(--btn); border: 1px solid transparent; padding: 4px 5px; box-sizing: border-box; cursor: pointer;
  display: flex; flex-direction: column; justify-content: space-between; font-size: 9.5px; color: var(--text); overflow: hidden; }
.dmpad:hover { background: var(--btnh); } .dmpad.sel { border-color: var(--accent); } .dmpad.empty { color: var(--faint); background: none; border: 1px dashed var(--line); }
.dmpad.lit { background: color-mix(in srgb, var(--accent) 40%, var(--btn)); }
.dmpad .pn { padding-right: 12px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.dmpad .pk { position: absolute; right: 4px; bottom: 3px; font: 8px var(--f-mono); color: var(--faint); }
.dmpad svg { width: 70%; height: 18px; display: block; }
.dmpad .ch { position: absolute; right: 4px; top: 4px; font: 8px var(--f-mono); color: var(--accent); }
.dmside h4 { margin: 0 0 4px; font-size: 12px; font-weight: 600; color: var(--text); display: flex; align-items: center; gap: 6px; }
.dmside h4 small { font-weight: 400; color: var(--faint); font-size: 10.5px; }
.dmside .bipic, .smwin .bipic { width: 100%; height: 84px; display: block; background: var(--groove); border-radius: 4px; margin-bottom: 4px; }
.dmside .src { display: flex; gap: 3px; margin: 2px 0 4px; } .dmside .src .sbt { height: 20px; }
.dmrows { display: grid; grid-template-columns: 1fr 1fr; gap: 0 12px; }
.dmnote { font-size: 10px; color: var(--faint); margin-top: 6px; line-height: 1.35; }
.smtop { display: flex; gap: 4px; align-items: center; margin-bottom: 6px; font-size: 10.5px; } .smtop .grow { flex: 1; } .smtop b { color: var(--text); font-weight: 600; }
.smtop .sbt { height: 20px; }
.smwin .bipic { height: 110px; }
.smkeys { display: block; width: 100%; height: 34px; margin: 2px 0 8px; }
.smrows { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0 12px; }
.smrows .seg { grid-column: 1 / -1; display: flex; gap: 10px; margin: 2px 0 4px; font-size: 10.5px; align-items: center; }
.smrows .seg > span { color: var(--dim); min-width: 44px; } .smrows .seg .sbt { height: 20px; }
</style>`);

// ---------- the sounds ----------
// a pad: its key, name, what makes it (a voice of Moody's own, or a sample), choke group, and the shape its picture takes
const VOICE = (n, k, shape, o = {}) => ({ n, k, voice: shape, ...o });
const SAMPLE = (n, k, file, seed, o = {}) => ({ n, k, file, seed, ...o });
// the kit a new Drum machine starts with: every sound made by Moody, so nothing has to ship with it
const KIT_MOODY = () => [
  VOICE('Kick', 36, 'kick'), VOICE('Rim', 37, 'click'), VOICE('Snare', 38, 'snare'), VOICE('Clap', 39, 'clap'),
  VOICE('Low tom', 45, 'tom'), VOICE('Mid tom', 47, 'tom'), VOICE('High tom', 50, 'tom'), VOICE('Closed hat', 42, 'hat', { choke: 1 }),
  VOICE('Open hat', 46, 'ohat', { choke: 1 }), VOICE('Crash', 49, 'cym'), VOICE('Ride', 51, 'ride'), VOICE('Cowbell', 56, 'bell'),
  VOICE('Shaker', 70, 'hat'), null, null, null,
];
const PADKEYS = [36, 37, 38, 39, 45, 47, 50, 42, 46, 49, 51, 56, 70, 40, 41, 43];
const VOICE_ROWS = {
  kick: [['Tune', 'A1 · 55 Hz', .3], ['Sweep', '+24 st', .6], ['Decay', '420 ms', .45], ['Click', '30 %', .3], ['Drive', '12 %', .12]],
  snare: [['Tune', '190 Hz', .45], ['Snares', '65 %', .65], ['Decay', '180 ms', .35], ['Snap', '50 %', .5], ['Tone', '2.4 kHz', .5]],
  clap: [['Claps', '4', .5], ['Spread', '11 ms', .4], ['Decay', '220 ms', .4], ['Tone', '1.2 kHz', .45]],
  hat: [['Tune', '8.0 kHz', .6], ['Decay', '45 ms', .15], ['Metal', '70 %', .7], ['Tone', '10 kHz', .7]],
  ohat: [['Tune', '8.0 kHz', .6], ['Decay', '480 ms', .55], ['Metal', '70 %', .7], ['Tone', '10 kHz', .7]],
  tom: [['Tune', '120 Hz', .4], ['Sweep', '+5 st', .25], ['Decay', '340 ms', .45], ['Skin', '40 %', .4]],
  cym: [['Tune', '5.0 kHz', .5], ['Decay', '2.2 s', .8], ['Metal', '85 %', .85], ['Tone', '7 kHz', .55]],
  ride: [['Tune', '4.2 kHz', .45], ['Decay', '1.6 s', .7], ['Bell', '40 %', .4], ['Metal', '60 %', .6]],
  bell: [['Tune', '560 Hz', .5], ['Decay', '260 ms', .35], ['Tone', '50 %', .5]],
  click: [['Tune', '1.7 kHz', .55], ['Decay', '30 ms', .1], ['Tone', '60 %', .6]],
};
const PAD_ROWS = [['Level', '0.0 dB', .75], ['Pan', 'C', .5], ['Velocity', '70 %', .7], ['Start', '0 ms', 0]];
const SAMPLE_ROWS = [['Tune', '+0 st', .5], ['Fine', '+0 ct', .5], ['Start', '12 ms', .05], ['End', '100 %', 1], ['Attack', '0 ms', 0], ['Decay', 'Whole', 1]];
S.dm = null; // { tid, pad, lit }

// a sound's level over its length (a made sound) or its waveform (a sample), for a pad and for the side
function soundPath(p, W, H, big) {
  const r = rng(p.seed || p.k * 7), mid = H / 2, N = big ? 160 : 40;
  const len = { kick: .5, snare: .3, clap: .35, hat: .08, ohat: .6, tom: .45, cym: 1, ride: .9, bell: .3, click: .05 }[p.voice] ?? (p.len || .7);
  let top = '', low = '';
  for (let i = 0; i <= N; i++) {
    const x = i / N * W, t = i / N, env = t > len ? 0 : (p.voice === 'clap' && t < .08 ? .5 + .5 * Math.sin(t * 160) : 1) * Math.exp(-t / len * 4) * (p.file ? .55 + .45 * Math.abs(Math.sin(t * 19 + (p.seed || 1))) : 1);
    const a = env * (mid - 1) * (p.voice === 'kick' ? 1 : .55 + .45 * r());
    top += (top ? 'L' : 'M') + x.toFixed(1) + ' ' + (mid - a).toFixed(1); low = 'L' + x.toFixed(1) + ' ' + (mid + a).toFixed(1) + low;
  }
  return `${top} ${low} Z`;
}
function padSvg(p) { return `<svg viewBox="0 0 60 16" preserveAspectRatio="none"><path d="${soundPath(p, 60, 16)}" fill="${p.file ? 'var(--t2)' : 'var(--dim)'}" opacity=".8"/></svg>`; }
function padPicture(p) {
  const W = 300, H = 84;
  const marks = p.file ? `<line x1="4" x2="4" y1="2" y2="${H - 2}" stroke="var(--accent)" stroke-width="2"/><text class="gt" x="8" y="11" style="fill:var(--accent)">start</text>` : '';
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none"><line class="gl" x1="0" x2="${W}" y1="${H / 2}" y2="${H / 2}"/>
    <path d="${soundPath(p, W, H, true)}" fill="color-mix(in srgb, ${p.file ? 'var(--t2)' : 'var(--accent)'} 45%, transparent)" stroke="${p.file ? 'var(--t2)' : 'var(--accent)'}" stroke-width=".6"/>${marks}
    <text class="gt" x="${W - 4}" y="11" text-anchor="end">${p.file ? esc(p.file) : 'made by Moody · ' + p.voice}</text><text class="gt" x="${W - 4}" y="${H - 3}" text-anchor="end">${p.file ? (p.secs || '0.42') + ' s' : ''}</text></svg>`;
}
const rowsHtml = rows => rows.map(([n, v, x]) => `<div class="param"><span>${n}</span><span class="v">${v}</span><div class="g" data-drag="param"><i style="width:${x * 100}%"></i></div></div>`).join('');
const noteName = k => ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'][k % 12] + (Math.floor(k / 12) - 1);

function renderDrumMachine(t) {
  const kit = t.kit, d = S.dm && S.dm.tid === t.id ? S.dm : (S.dm = { tid: t.id, pad: 2, lit: -1 }), sel = kit[d.pad];
  // pads 1 to 4 at the bottom, as on a drum machine's face
  const order = [12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3];
  const pads = order.map(i => { const p = kit[i];
    if (!p) return `<div class="dmpad empty ${d.pad === i ? 'sel' : ''}" data-act="dmpad" data-v="${i}" ${tip('An empty pad: drop a file or an item on it, or record into it')}><span class="pk">${noteName(PADKEYS[i])}</span><span class="pn">Pad ${i + 1}</span><span>drop a sound</span></div>`;
    return `<div class="dmpad ${d.pad === i ? 'sel' : ''} ${d.lit === i ? 'lit' : ''}" data-act="dmpad" data-v="${i}" ${tip(`${p.n} — click plays it and shows it; drop a sound on it to replace it`)}><span class="pk">${noteName(p.k)}</span><span class="pn">${esc(p.n)}</span>${padSvg(p)}${p.choke ? `<span class="ch" ${tip('Choke group ' + p.choke + ': one of the group stops the others')}>⊘${p.choke}</span>` : ''}</div>`; }).join('');
  const side = sel ? `<h4>${esc(sel.n)}<small>pad ${d.pad + 1} · ${noteName(sel.k)}${sel.choke ? ' · choke ' + sel.choke : ''}</small></h4>
    <div class="src">${sbt('Made by Moody', !sel.file, 'dmsrc', 'voice', tip('A sound Moody makes as it plays: no file, any length, its own values'))}${sbt(sel.file ? 'Sample' : 'Sample…', !!sel.file, 'dmsrc', 'file', tip('A sound file, or drop an item or a file on the pad'))}${sbt('Record…', false, 'toast', 'Records the track’s input into the pad: the next sound, from its attack', tip('Records into the pad from the track’s input'))}</div>
    ${padPicture(sel)}
    <div class="dmrows">${rowsHtml(sel.file ? SAMPLE_ROWS : VOICE_ROWS[sel.voice] || [])}${rowsHtml(PAD_ROWS)}
    <div class="param"><span>Choke</span><span class="v">${sel.choke ? 'group ' + sel.choke : 'none'}</span></div><div class="param"><span>Out</span><span class="v">${sel.out || 'Kit'}</span></div></div>`
    : `<h4>Pad ${d.pad + 1}<small>empty · ${noteName(PADKEYS[d.pad])}</small></h4><svg class="bipic" viewBox="0 0 300 84"><rect x="6" y="6" width="288" height="72" rx="4" fill="none" stroke="var(--faint)" stroke-dasharray="4 3"/><text class="gt" x="150" y="40" text-anchor="middle">Drop a sound file or an item here</text><text class="gt" x="150" y="53" text-anchor="middle">or choose a sound Moody makes</text></svg>`;
  return `<div class="dmbar"><span>Kit</span>${sbt(esc(t.kitName || 'Moody kit') + ' ▾', false, 'toast', 'Kits are presets: Moody kit, your own, or one saved from a song')}<span class="grow"></span>${sbt('Slice an item…', false, 'toast', 'Right click an audio item › Slice to a drum machine…')}${sbt('Drum grid', false, 'dmgrid', '', tip('The pads are the rows of this track’s drum grid'))}</div>
    <div class="dmgrid"><div class="dmpads">${pads}</div><div class="dmside">${side}</div></div>
    <div class="dmnote">Each pad is a row of the drum grid, with its name and key: rename a pad and the row follows. A sound dropped on a pad replaces it; on an empty one, several fill the pads after it.</div>`;
}

// the Sampler: one sound over the keys
const SM = { file: 'Rhodes C3.wav', seed: 41, secs: '3.80', root: 48, lo: 36, hi: 72, play: 0, trig: 1 };
function samplerWave() {
  const W = 540, H = 110, x = f => 4 + f * (W - 8), mid = H / 2, r = rng(SM.seed);
  let top = '', low = '';
  for (let i = 0; i <= 260; i++) { const t = i / 260, env = (t < .01 ? t / .01 : 1) * Math.exp(-t * 2.2) * (.75 + .25 * Math.sin(t * 90)), a = env * (mid - 6) * (.8 + .2 * r());
    top += (top ? 'L' : 'M') + x(t).toFixed(1) + ' ' + (mid - a).toFixed(1); low = 'L' + x(t).toFixed(1) + ' ' + (mid + a).toFixed(1) + low; }
  const mark = (f, n, c, dash) => `<line x1="${x(f)}" x2="${x(f)}" y1="2" y2="${H - 2}" stroke="${c}" stroke-width="${dash ? 1.4 : 2}" ${dash ? 'stroke-dasharray="3 2"' : ''}/><text class="gt" x="${x(f) + 3}" y="${H - 4}" style="fill:${c}">${n}</text>`;
  const loop = SM.trig === 2 ? `<rect x="${x(.42)}" y="2" width="${x(.7) - x(.42)}" height="${H - 4}" fill="color-mix(in srgb, var(--accent) 12%, transparent)"/>${mark(.42, 'loop', 'var(--accent)', 1)}${mark(.7, '', 'var(--accent)', 1)}` : '';
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none">${loop}<line class="gl" x1="0" x2="${W}" y1="${mid}" y2="${mid}"/><path d="${top} ${low} Z" fill="color-mix(in srgb, var(--t2) 40%, transparent)" stroke="var(--t2)" stroke-width=".6"/>
    ${mark(.004, 'start', 'var(--text)')}${mark(.96, 'end', 'var(--text)')}<text class="gt" x="${W - 6}" y="12" text-anchor="end">${SM.file} · ${SM.secs} s · found C3</text></svg>`;
}
function samplerKeys() {
  const W = 540, lo = 24, hi = 96, n = hi - lo, kw = W / (n * 7 / 12), white = [0, 2, 4, 5, 7, 9, 11];
  let whites = '', blacks = '', xi = 0; const xs = {};
  for (let k = lo; k < hi; k++) if (white.includes(k % 12)) { xs[k] = xi * kw; whites += `<rect x="${(xi * kw).toFixed(1)}" y="8" width="${(kw - .6).toFixed(1)}" height="26" fill="${k >= SM.lo && k <= SM.hi ? 'color-mix(in srgb, var(--t2) 28%, var(--panel))' : 'var(--panel)'}" stroke="var(--line)" stroke-width=".6"/>`; xi++; }
  for (let k = lo; k < hi; k++) if (!white.includes(k % 12)) blacks += `<rect x="${(xs[k - 1] + kw * .62).toFixed(1)}" y="8" width="${(kw * .7).toFixed(1)}" height="16" fill="var(--dim)"/>`;
  const root = xs[SM.root] + kw / 2;
  return `<svg class="smkeys" viewBox="0 0 ${W} 36" preserveAspectRatio="none">${whites}${blacks}<rect x="${xs[SM.lo]}" y="2" width="${xs[SM.hi] + kw - xs[SM.lo]}" height="4" rx="2" fill="var(--t2)"/>
    <circle cx="${root}" cy="29" r="3" fill="var(--accent)"/></svg>`;
}
function renderSampler() {
  const seg = (n, opts, k, why) => `<div class="seg"><span>${n}</span>${opts.map((o, i) => sbt(o, SM[k] === i, 'smset', k + ':' + i, tip(why[i]))).join('')}</div>`;
  return `<div class="smtop"><b>${SM.file}</b><span>root <b>C3</b> (found) · plays C2 to C5</span><span class="grow"></span>${sbt('Replace…', false, 'toast', 'Choose a file, or drop a file or an item on the waveform')}</div>
    ${samplerWave()}${samplerKeys()}
    <div class="smrows">${seg('Pitch', ['Repitch', 'Keep length'], 'play', ['Higher keys play it faster, like tape', 'Every key as long as the sample, stretched as Moody stretches items'])}
    ${seg('Plays', ['One shot', 'While held', 'Loop'], 'trig', ['The whole sound, whatever the note’s length', 'Until the key is let go, then the release', 'Round the loop while held, then the release'])}
    ${rowsHtml([['Attack', '2 ms', .05], ['Decay', '1.2 s', .4], ['Sustain', '−6 dB', .7]])}${rowsHtml([['Release', '400 ms', .3], ['Filter', '6.0 kHz', .7], ['Resonance', '10 %', .1]])}${rowsHtml([['Glide', '0 ms', 0], ['Voices', '16', .5], ['Velocity', '60 %', .6]])}</div>`;
}

// ---------- the windows: an instrument window with Moody's own face ----------
const drawPlugWinBeforeSampler = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeSampler(p); const t = byId(p.t); // eslint-disable-line no-func-assign
  if (p.v !== 'inst' || !['Drum machine', 'Sampler'].includes(t.inst)) return;
  const d = win.lastElementChild, body = d.querySelector('.pbody'); d.classList.add(t.inst === 'Sampler' ? 'smwin' : 'dmwin');
  body.innerHTML = t.inst === 'Sampler' ? renderSampler() : renderDrumMachine(t);
};
Object.assign(ACT2, {
  dmpad: v => { S.dm.pad = +v; S.dm.lit = +v; render(); setTimeout(() => { if (S.dm) { S.dm.lit = -1; render(); } }, 160); },
  dmsrc: v => { const t = byId(S.dm.tid), p = t.kit[S.dm.pad]; if (!p) return;
    if (v === 'file' && !p.file) Object.assign(p, { file: p.n + '.wav', seed: p.k, secs: '0.38' }); else if (v === 'voice' && p.file) { delete p.file; p.voice = p.voice || 'snare'; } render(); },
  dmgrid: () => { const tid = S.dm.tid; DEMOS.kitgrid(tid); render(); },
  smset: v => { const [k, i] = v.split(':'); SM[k] = +i; render(); },
});

// ---------- states ----------
const DRUMS0 = { ...byId('drums') };
const resetExtrasSampler = resetExtras;
resetExtras = () => { resetExtrasSampler(); S.dm = null; Object.assign(byId('drums'), { name: DRUMS0.name, inst: DRUMS0.inst, kit: undefined, kitName: undefined });
  ['slices', 'keys'].forEach(id => { const i = T.findIndex(t => t.id === id); if (i >= 0) T.splice(i, 1); delete ITEMS[id]; levels[id] && delete levels[id]; });
  if (S.ed && S.ed.map === 'Drum machine') { S.ed.map = null; GM = MAPS['General MIDI']; } delete MAPS['Drum machine']; };
function drumMachineOn(tid, kit, name) {
  const t = byId(tid); t.inst = 'Drum machine'; t.kit = kit; t.kitName = name;
  MAPS['Drum machine'] = kit.map((p, i) => p && [p.k, p.n]).filter(Boolean).sort((a, b) => b[0] - a[0]);
  return t;
}
function addTrackAfter(after, tr) { levels[tr.id] = levels[tr.id] || { l: 0, r: 0, tl: 0 }; if (!byId(tr.id)) T.splice(T.findIndex(t => t.id === after) + 1, 0, tr); return byId(tr.id); }
function openInst(tid, x = 300, y = 96) { S.plugwins = []; openPlug(tid, 'inst'); S.plugwins[0].x = x; S.plugwins[0].y = y; }

Object.assign(DEMOS, {
  kit: () => { calm(); S.lower = false; const t = drumMachineOn('drums', KIT_MOODY(), 'Moody kit'); t.name = 'Drums'; S.sel = new Set(['drums']); S.pathSel = new Set(['drums']);
    openInst('drums'); S.dm = { tid: 'drums', pad: 0, lit: -1 }; S.msg = 'A Drum machine: every sound made by Moody as it plays, nothing to install. Click a pad to hear it'; },
  kitsample: () => { DEMOS.kit(); const kit = byId('drums').kit;
    kit[3] = SAMPLE('Snap', 39, 'Snap from Vocal.wav', 7, { secs: '0.21' }); kit[13] = SAMPLE('Tamb', 40, 'Tambourine.wav', 9, { secs: '0.64' }); kit[14] = SAMPLE('Shout', 41, 'Vocal 2026-11-17 bar 12.wav', 13, { secs: '0.48', out: 'own track' });
    drumMachineOn('drums', kit, 'Moody kit · changed'); S.dm.pad = 3; S.msg = 'Samples on three pads: dropped from the Finder, or an item dragged from the lanes (a snap cut from the Vocal)'; },
  kitgrid: (tid = 'drums') => { if (tid === 'drums') { DEMOS.kit(); } S.plugwins = []; S.ed.tid = tid; S.ed.i = tid === 'drums' ? 3 : 0; byId(tid).drum = true; S.ed.map = 'Drum machine'; GM = MAPS['Drum machine'];
    S.panel = 'editor'; S.lower = true; S.focus = 'editor'; S.sel = new Set([tid]); openInst(tid, 640, 60); S.msg = 'The drum grid’s rows are the pads, by name: no drum map to set up'; },
  slice: () => { calm(); S.lower = false;
    const tr = addTrackAfter('gr', { id: 'slices', name: 'Guitar Left slices', c: 2, kind: 'midi', parent: null, input: 'MIDI', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' });
    const src = ITEMS.gl[1], kit = Array.from({ length: 16 }, (_, i) => i < 12 ? SAMPLE('Slice ' + (i + 1), PADKEYS[i], `Guitar Left · ${(i / 2 + 1).toFixed(1)}`, 60 + i, { len: .9, secs: '0.' + (30 + i * 3) }) : null);
    drumMachineOn('slices', kit, 'Guitar Left slices');
    const notes = Array.from({ length: 24 }, (_, i) => ({ s: i * .66, d: .5, p: PADKEYS[i % 12], v: 100 }));
    ITEMS.slices = [mk(src.a, src.b, 'Guitar Left slices', 77, { notes })];
    S.sel = new Set(['slices']); S.pathSel = new Set(['slices']); openInst('slices', 420, 96); S.dm = { tid: 'slices', pad: 4, lit: -1 };
    S.msg = 'Slice to a drum machine: a pad per transient, and a MIDI item that plays them as recorded. Move notes to play it in a new order'; },
  sampler: () => { calm(); S.lower = false;
    addTrackAfter('drums', { id: 'keys', name: 'Rhodes', c: 5, kind: 'midi', parent: null, input: 'MIDI', inst: 'Sampler', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' });
    ITEMS.keys = [mk(4, 12, 'MIDI', 51)]; Object.assign(SM, { play: 0, trig: 1 }); S.sel = new Set(['keys']); S.pathSel = new Set(['keys']); openInst('keys', 300, 96);
    S.msg = 'A Sampler: one sound over the keys. Drop a file or an item on it; its pitch is found for the root key'; },
  samplerloop: () => { DEMOS.sampler(); SM.trig = 2; SM.play = 1; S.msg = 'Loop while held, every key as long as the sample: Keep length stretches it the way Moody stretches items'; },
});
MENUS.item.splice(MENUS.item.indexOf('Render items in place') + 1, 0, 'Slice to a drum machine…');
MACT['Slice to a drum machine…'] = 'slicego';
ACT2.slicego = () => { DEMOS.slice(); render(); };
