// The mock of the window, 31: a face for the Piano, Moody's modelled grand (proposal, #piano). The instrument window
// shows the 88 keys, lit while their strings ring (longer while the dampers are lifted), the dampers over them, the
// three pedals, presets and the rows. A key plays when pressed (lower on the key is louder), a drag across the keys is a
// glissando, a pedal holds while pressed: by mouse or by finger, several fingers at once.
// The rows and presets are the two tables below: when the model's rows change, change them there and nothing else.
'use strict';

// ---------- the rows and presets: the only place they are named ----------
// [group, row, min, max, default, unit, what it does]
const PIANO_ROWS = [
  ['Touch', 'Hardness', 25, 200, 100, '%', 'The felt of the hammers: harder is brighter, with a harder attack'],
  ['Touch', 'Variation', 0, 200, 100, '%', 'How much one strike differs from the next: 0 makes every strike alike'],
  ['Touch', 'Action noise', 0, 300, 100, '%', 'The keys landing, the dampers returning, the pedals'],
  ['Strings', 'Sympathetic', 0, 100, 19, '%', 'How much open strings take up the sound of the others'],
  ['Strings', 'Phantoms', 0, 200, 100, '%', 'The partials of the strings stretching along their length'],
  ['Strings', 'Stretch', 0, 200, 100, '%', 'A loud note starts a little sharp and settles'],
  ['Room', 'Room', 0, 100, 84, '%', 'The room’s reflections and tail; the piano’s own sound stays'],
  ['Room', 'Level', -24, 12, 0, 'dB', 'The level out'],
];
// a preset is the rows it changes from the defaults
const PIANO_PRESETS = {
  Grand: {},
  Bright: { Hardness: 150, Room: 70 },
  Mellow: { Hardness: 55, 'Action noise': 70, Room: 90 },
  Close: { Room: 25, 'Action noise': 160, Sympathetic: 12 },
  Dry: { Room: 0, Sympathetic: 10 },
};
const PIANO_PEDALS = [ // left to right, as under a piano
  ['soft', 'Soft', 'CC 67', 'Una corda: the hammers move over and strike fewer strings, softer and darker'],
  ['sost', 'Sostenuto', 'CC 66', 'Keeps the dampers up of the keys held when it went down, and only those'],
  ['sus', 'Sustain', 'CC 64', 'Lifts every damper; part way down, the dampers only touch the strings'],
];

document.head.insertAdjacentHTML('beforeend', `<style>
.plugwin.pnwin { width: 680px; }
.win .plugwin.pnwin .pbody { height: auto; display: block; place-items: normal; background: var(--panel); color: var(--dim); text-align: left; padding: 8px 10px 10px; }
.pnbar { display: flex; align-items: center; gap: 4px; margin-bottom: 6px; font-size: 10.5px; }
.pnbar .grow { flex: 1; } .pnbar .sbt { height: 20px; }
.pnbar .last { font: 10px var(--f-mono); color: var(--faint); margin-right: 6px; }
#pnkeys { display: block; width: 100%; height: 96px; touch-action: none; cursor: pointer; }
.pnlow { display: grid; grid-template-columns: 172px 1fr; gap: 12px; margin-top: 8px; }
.pnpeds { display: flex; justify-content: center; gap: 6px; align-items: flex-start; padding-top: 2px; }
.pnped { width: 52px; text-align: center; font-size: 9.5px; color: var(--dim); touch-action: none; cursor: pointer; user-select: none; -webkit-user-select: none; }
.pnped .pd { position: relative; width: 36px; margin: 0 auto 3px; height: 58px; border-radius: 6px 6px 12px 12px; background: var(--btn); border: 1px solid var(--line); overflow: hidden; }
.pnped:hover .pd { background: var(--btnh); }
.pnped .pd i { position: absolute; left: 0; right: 0; top: 0; background: color-mix(in srgb, var(--accent) 55%, transparent); }
.pnped b { display: block; font-weight: 600; color: var(--text); } .pnped small { font: 8px var(--f-mono); color: var(--faint); }
.pnrows { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0 12px; }
.pnrows h5 { margin: 0 0 1px; font-size: 9.5px; font-weight: 600; color: var(--faint); text-transform: uppercase; letter-spacing: .05em; }
.pnrows .g { touch-action: none; }
</style>`);

// ---------- the piano's state in the mock ----------
const PN = { preset: 'Grand', changed: false, vals: {}, ring: new Float32Array(88), held: new Map(), ped: { soft: 0, sost: 0, sus: 0 }, sostKeys: new Set(), last: '', raf: 0, t: 0 };
const pnDefaults = name => Object.fromEntries(PIANO_ROWS.map(r => [r[1], name in PIANO_PRESETS && r[1] in PIANO_PRESETS[name] ? PIANO_PRESETS[name][r[1]] : r[4]]));
PN.vals = pnDefaults('Grand');
const pnRow = n => PIANO_ROWS.find(r => r[1] === n);
const pnText = (n, v) => pnRow(n)[5] === 'dB' ? (v > 0 ? '+' : v < 0 ? '−' : '') + Math.abs(v).toFixed(1) + ' dB' : Math.round(v) + ' %';
const pnPos = (n, v) => { const r = pnRow(n); return (v - r[2]) / (r[3] - r[2]); };
const pnName = k => noteName(k + 21);
const pnHeldKeys = () => new Set(PN.held.values());
// a damper is up when its key is down, when the sustain is down, or when the sostenuto caught it
const pnDamperUp = k => pnHeldKeys().has(k) || PN.ped.sus >= .5 || (PN.ped.sost && PN.sostKeys.has(k));

// ---------- the keyboard: keys lit while their strings ring, the dampers above them ----------
const PNW = 660, PNH = 96, PN_RAIL = 9, PN_KEYS = 74, PN_WHITE = [0, 2, 4, 5, 7, 9, 11];
const pnIsWhite = k => PN_WHITE.includes((k + 21) % 12);
function pnGeo() { // white keys from A0, black keys over them
  const kw = PNW / 52, xs = []; let wi = 0;
  for (let k = 0; k < 88; k++) if (pnIsWhite(k)) xs[k] = [wi++ * kw, kw]; else xs[k] = [wi * kw - kw * .32, kw * .64];
  return { kw, xs };
}
function pnKeyAt(x, y) {
  const { xs } = pnGeo(), ky = y - PN_RAIL;
  if (ky >= 0 && ky < PN_KEYS * .62) for (let k = 0; k < 88; k++) if (!pnIsWhite(k) && x >= xs[k][0] && x < xs[k][0] + xs[k][1]) return k;
  for (let k = 0; k < 88; k++) if (pnIsWhite(k) && x >= xs[k][0] && x < xs[k][0] + xs[k][1]) return k;
  return -1;
}
function pnDraw() {
  const cv = win.querySelector('#pnkeys'); if (!cv) return;
  const dpr = window.devicePixelRatio || 1; if (cv.width !== PNW * dpr) { cv.width = PNW * dpr; cv.height = PNH * dpr; }
  const x = cv.getContext('2d'); x.setTransform(dpr, 0, 0, dpr, 0, 0); x.clearRect(0, 0, PNW, PNH);
  const { xs } = pnGeo(), acc = col('--accent'), held = pnHeldKeys(), y0 = PN_RAIL;
  const lit = (k, base) => { const l = Math.min(1, PN.ring[k]); x.fillStyle = base; return l; };
  // white keys, then black keys over them
  for (const white of [true, false]) for (let k = 0; k < 88; k++) {
    if (pnIsWhite(k) !== white) continue;
    const [kx, w] = xs[k], h = white ? PN_KEYS : PN_KEYS * .62, down = held.has(k);
    x.fillStyle = white ? col('--keyw') || '#e9e7e2' : col('--keyb') || '#26272b'; x.fillRect(kx + .4, y0 + (down ? 1 : 0), w - .8, h - (down ? 1 : 0));
    const l = lit(k); if (l > .01) { x.globalAlpha = .25 + .65 * l; x.fillStyle = acc; x.fillRect(kx + .4, y0 + (down ? 1 : 0), w - .8, h - (down ? 1 : 0)); x.globalAlpha = 1; }
    if (white) { x.strokeStyle = col('--line'); x.lineWidth = .6; x.strokeRect(kx + .4, y0, w - .8, h); }
    if (down) { x.fillStyle = 'rgba(0,0,0,.18)'; x.fillRect(kx + .4, y0 + h - 3, w - .8, 3); }
  }
  // the dampers: a dash over each key, lifted (and lit) when the damper is up; the top 18 keys have none
  for (let k = 0; k < 88; k++) {
    const [kx, w] = xs[k], cx = kx + w / 2; if (k > 69) continue;
    const up = pnDamperUp(k), part = !up && PN.ped.sus > 0 ? PN.ped.sus : 0;
    x.fillStyle = up ? acc : col('--faint'); x.globalAlpha = up ? .9 : .45 + part * .3;
    x.fillRect(cx - 1.6, up ? 1 : 4 - part * 2.4, 3.2, 2.4);
  }
  x.globalAlpha = 1;
  // C1 to C8 under the keys
  x.fillStyle = col('--faint'); x.font = `8px ${col('--f-mono') || 'monospace'}`; x.textAlign = 'center';
  for (let k = 3; k < 88; k += 12) x.fillText(pnName(k), xs[k][0] + xs[k][1] / 2, y0 + PN_KEYS + 9);
}
function pnPeds() {
  win.querySelectorAll('.pnped').forEach(el => { const i = el.querySelector('i'); if (i) i.style.height = PN.ped[el.dataset.p] * 100 + '%'; });
}

// ---------- the sound, as the face shows it: a string rings while its damper is up, and stops soon after it falls ----------
function pnTick(now) {
  const dt = Math.min(.05, (now - (PN.t || now)) / 1000); PN.t = now; let on = false;
  for (let k = 0; k < 88; k++) {
    if (PN.ring[k] < .005) { PN.ring[k] = 0; continue; }
    const tauUp = 1.5 + 9 * (1 - k / 88), part = pnDamperUp(k) || k > 69 ? 1 : PN.ped.sus, tau = .07 + (tauUp - .07) * part ** 2;
    PN.ring[k] *= Math.exp(-dt / tau); on = true;
  }
  pnDraw(); PN.raf = on || PN.seq ? requestAnimationFrame(pnTick) : 0; if (!PN.raf) PN.t = 0;
}
const pnWake = () => { if (!PN.raf) PN.raf = requestAnimationFrame(pnTick); };
function pnOn(k, v, id = 'seq') {
  PN.held.set(id, k); PN.ring[k] = Math.max(PN.ring[k], .35 + .65 * v / 127);
  PN.last = `${pnName(k)} · ${v}`; const l = win.querySelector('.pnbar .last'); if (l) l.textContent = PN.last; pnWake();
}
function pnOff(id) { PN.held.delete(id); pnWake(); }
function pnPedal(p, v) {
  if (p === 'sost') { if (v && !PN.ped.sost) PN.sostKeys = pnHeldKeys(); if (!v) PN.sostKeys = new Set(); }
  PN.ped[p] = v; pnPeds(); pnWake();
}

// ---------- the face ----------
function renderPiano() {
  const rows = ['Touch', 'Strings', 'Room'].map(g => `<div><h5>${g}</h5>${PIANO_ROWS.filter(r => r[0] === g).map(([, n, , , , , why]) =>
    `<div class="param" ${tip(why + ' — drag; double click for the preset’s value', '', 'fx.set_params')}><span>${n}</span><span class="v" data-pnv="${esc(n)}">${pnText(n, PN.vals[n])}</span><div class="g" data-pnrow="${esc(n)}"><i style="width:${pnPos(n, PN.vals[n]) * 100}%"></i></div></div>`).join('')}</div>`).join('');
  const peds = PIANO_PEDALS.map(([p, n, cc, why]) => `<div class="pnped" data-p="${p}" ${tip(why + ' — hold it down', cc)}><div class="pd"><i style="height:${PN.ped[p] * 100}%"></i></div><b>${n}</b><small>${cc}</small></div>`).join('');
  const presets = Object.keys(PIANO_PRESETS).map(n => sbt(n + (PN.preset === n && PN.changed ? ' ·' : ''), PN.preset === n, 'pnpreset', n, tip(PN.preset === n && PN.changed ? 'Changed: click to go back to it' : 'Preset: ' + n))).join('');
  return `<div class="pnbar"><div class="grp seg">${presets}</div>${sbt('Save…', false, 'toast', 'Saves these rows as a preset of your own, beside Moody’s', tip('Save as a preset of your own'))}<span class="grow"></span><span class="last" ${tip('The last key played, and how hard')}>${PN.last}</span></div>
    <canvas id="pnkeys" ${tip('Press a key to play it, lower on the key is louder; drag across for a glissando. Lit while the strings ring; the dashes above are the dampers')}></canvas>
    <div class="pnlow"><div class="pnpeds">${peds}</div><div class="pnrows">${rows}</div></div>`;
}
const drawPlugWinBeforePiano = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforePiano(p); const t = byId(p.t); // eslint-disable-line no-func-assign
  if (p.v !== 'inst' || t.inst !== 'Piano') return;
  const d = win.lastElementChild; d.classList.add('pnwin'); d.querySelector('.pbody').innerHTML = renderPiano(); pnDraw();
};

// ---------- pointer: keys, pedals and rows, each finger on its own ----------
const pnPress = new Map(); // pointerId → what it holds
win.addEventListener('pointerdown', e => {
  const cv = e.target.closest && e.target.closest('#pnkeys'), ped = e.target.closest && e.target.closest('.pnped'), row = e.target.closest && e.target.closest('[data-pnrow]');
  if (!cv && !ped && !row) return; if (e.button) return; e.preventDefault(); e.stopImmediatePropagation(); hideTip();
  if (cv) { const r = cv.getBoundingClientRect(), mx = (e.clientX - r.left) * PNW / r.width, my = (e.clientY - r.top) * PNH / r.height, k = pnKeyAt(mx, my); if (k < 0) return;
    const h = pnIsWhite(k) ? PN_KEYS : PN_KEYS * .62, v = Math.round(clamp(30 + 97 * (my - PN_RAIL) / h, 20, 127));
    pnPress.set(e.pointerId, { kind: 'key', cv, k }); pnOn(k, v, e.pointerId); setMsg(`${pnName(k)}, velocity ${v}: lower on a key is louder`); return; }
  if (ped) { const p = ped.dataset.p; pnPress.set(e.pointerId, { kind: 'ped', p }); pnPedal(p, 1);
    setMsg(p === 'sus' ? 'Sustain down: every damper lifts' : p === 'sost' ? `Sostenuto down: ${PN.sostKeys.size ? 'the dampers of the keys held stay up' : 'no key held, so it holds nothing'}` : 'Soft pedal down: una corda'); return; }
  if (e.detail >= 2) { const n = row.dataset.pnrow; PN.vals[n] = pnDefaults(PN.preset)[n]; pnChanged(); return render(); }
  pnPress.set(e.pointerId, { kind: 'row', n: row.dataset.pnrow, el: row, x: e.clientX, w: row.clientWidth, v0: pnPos(row.dataset.pnrow, PN.vals[row.dataset.pnrow]) });
  row.parentElement.classList.add('held');
}, true);
window.addEventListener('pointermove', e => {
  const h = pnPress.get(e.pointerId); if (!h) return;
  if (h.kind === 'key') { const r = h.cv.getBoundingClientRect(), mx = (e.clientX - r.left) * PNW / r.width, my = (e.clientY - r.top) * PNH / r.height, k = pnKeyAt(mx, Math.max(PN_RAIL, my));
    if (k >= 0 && k !== h.k) { h.k = k; pnOn(k, 80, e.pointerId); } return; } // a glissando: the next key, at an even velocity
  if (h.kind === 'row') { const R = pnRow(h.n), p = clamp(h.v0 + (e.clientX - h.x) / h.w * (e.shiftKey ? .2 : 1), 0, 1), v = R[2] + p * (R[3] - R[2]);
    PN.vals[h.n] = R[5] === 'dB' ? Math.round(v * 10) / 10 : Math.round(v); h.el.firstElementChild.style.width = pnPos(h.n, PN.vals[h.n]) * 100 + '%';
    const t = win.querySelector(`[data-pnv="${h.n}"]`); if (t) t.textContent = pnText(h.n, PN.vals[h.n]); }
});
function pnUp(e) {
  const h = pnPress.get(e.pointerId); if (!h) return; pnPress.delete(e.pointerId);
  if (h.kind === 'key') pnOff(e.pointerId);
  if (h.kind === 'ped') { pnPedal(h.p, 0); setMsg(h.p === 'sus' ? 'Sustain up: the dampers fall, the strings stop' : h.p === 'sost' ? 'Sostenuto up' : 'Soft pedal up'); }
  if (h.kind === 'row') { h.el.parentElement.classList.remove('held'); pnChanged(); S.msg = `${h.n}: ${pnText(h.n, PN.vals[h.n])}`; render(); }
}
window.addEventListener('pointerup', pnUp); window.addEventListener('pointercancel', pnUp);
function pnChanged() { const d = pnDefaults(PN.preset); PN.changed = PIANO_ROWS.some(r => PN.vals[r[1]] !== d[r[1]]); }

Object.assign(ACT2, {
  pnpreset: n => { PN.preset = n; PN.vals = pnDefaults(n); PN.changed = false; S.msg = `Preset ${n}` + (Object.keys(PIANO_PRESETS[n]).length ? ': ' + Object.entries(PIANO_PRESETS[n]).map(([r, v]) => `${r} ${pnText(r, v)}`).join(', ') : ': every row as it starts'); render(); },
});

// ---------- states ----------
function pnStop() { if (PN.seq) { PN.seq.forEach(clearTimeout); PN.seq = null; } PN.held.clear(); PN.ring.fill(0); PN.sostKeys = new Set(); Object.assign(PN.ped, { soft: 0, sost: 0, sus: 0 }); PN.last = ''; }
const resetExtrasPiano = resetExtras;
resetExtras = () => { resetExtrasPiano(); pnStop(); Object.assign(PN, { preset: 'Grand', changed: false, vals: pnDefaults('Grand') });
  const i = T.findIndex(t => t.id === 'piano'); if (i >= 0) T.splice(i, 1); delete ITEMS.piano; delete levels.piano; };
function pianoTrack() {
  calm(); S.lower = false;
  addTrackAfter('drums', { id: 'piano', name: 'Piano', c: 3, kind: 'midi', parent: null, input: 'MIDI', inst: 'Piano', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' });
  ITEMS.piano = [mk(2, 10, 'MIDI', 63)]; S.sel = new Set(['piano']); S.pathSel = new Set(['piano']); openInst('piano', 220, 80);
}
const pnKey = n => n - 21; // a MIDI note to a key
// a phrase that shows the pedal: I, V, vi, IV in broken chords, the pedal changed just after each chord, the last half down
function pnPhrase() {
  const ev = [], beat = .42, chords = [[36, 48, 55, 60, 64, 72], [43, 50, 55, 59, 62, 74], [45, 52, 57, 60, 64, 76], [41, 48, 53, 57, 60, 77]];
  chords.forEach((c, i) => { const t0 = i * 4 * beat;
    ev.push([t0 + .02, 'ped', 'sus', 0], [t0 + .16, 'ped', 'sus', i === 3 ? .5 : 1]);
    c.forEach((n, j) => { const t = t0 + j * beat * .66; ev.push([t, 'on', pnKey(n), j ? 64 + j * 6 : 96], [t + beat * .5, 'off', pnKey(n)]); }); });
  ev.push([4 * 4 * beat + 1.2, 'ped', 'sus', 0]);
  return ev;
}
function pnPlay(ev, msgAt = {}) {
  PN.seq = ev.map(([t, k, a, b]) => setTimeout(() => {
    if (k === 'on') pnOn(a, b, 'seq' + a); if (k === 'off') pnOff('seq' + a); if (k === 'ped') pnPedal(a, b);
    if (msgAt[t]) setMsg(msgAt[t]);
  }, t * 1000));
  PN.seq.push(setTimeout(() => { PN.seq = null; }, (ev.at(-1)[0] + .1) * 1000));
}
Object.assign(DEMOS, {
  piano: () => { pianoTrack(); PN.ped.sus = 1; [36, 48, 55, 64, 67, 72].forEach(n => { PN.ring[pnKey(n)] = .6 + Math.random() * .3; }); [pnKey(64), pnKey(67), pnKey(72)].forEach((k, i) => PN.held.set('demo' + i, k)); PN.last = 'C5 · 88';
    S.msg = 'The Piano’s face: the keys light while their strings ring, the dampers lift over them. Press a key, or hold Sustain and play'; },
  pianoplay: () => { pianoTrack(); setTimeout(() => pnPlay(pnPhrase()), 300);
    S.msg = 'Played from the track: each chord rings under the pedal, the pedal changed just after it; the last chord half pedalled'; },
  pianosost: () => { pianoTrack(); PN.held.set('demo0', pnKey(36)); PN.held.set('demo1', pnKey(43)); PN.ring[pnKey(36)] = .8; PN.ring[pnKey(43)] = .7; pnPedal('sost', 1); PN.held.clear();
    const ev = [], beat = .3; [72, 76, 79, 84, 79, 76, 72, 67, 72, 76, 79, 84].forEach((n, i) => ev.push([.3 + i * beat, 'on', pnKey(n), 70 + (i % 4) * 8], [.3 + i * beat + beat * .45, 'off', pnKey(n)]));
    setTimeout(() => pnPlay(ev), 300);
    S.msg = 'Sostenuto: the low C and G were held when it went down, so their dampers stay up; the right hand stays short'; },
});
