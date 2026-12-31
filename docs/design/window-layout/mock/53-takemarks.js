// The mock of the window, 53: what went wrong with a take, on the take (proposal, #takemarks). A clip is the
// peak of the wave it was, in red, at its own time; three looks to choose from. Where the input left a hole the wave stops
// and a flat line goes on; a gap in the playback is a dotted line. They come while it records. The status
// line counts the places; a click opens the list, with each armed track's input and the delay a take is moved back by.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.win .tmk { position: absolute; z-index: 4; height: 42px; }
.win .pc.tmc { color: var(--armed); gap: 5px; } .tmc svg.tmi { width: 9px; height: 13px; }
.tmw { position: absolute; z-index: 40; right: 12px; bottom: 34px; width: 392px; max-height: 560px; overflow: auto; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); font-size: 12px; padding: 4px 0 8px; }
.tmw h6 { margin: 10px 14px 4px; font: 500 10px var(--f-ui); letter-spacing: .06em; text-transform: uppercase; color: var(--dim); display: flex; align-items: center; } .tmw h6 button { margin-left: auto; }
.win .tmw .ln { width: 100%; box-sizing: border-box; height: 28px; padding: 0 14px; display: grid; grid-template-columns: 14px 1fr auto; gap: 8px; align-items: center; text-align: left; color: var(--text); font-size: 12px; } .win .tmw button.ln:hover, .win .tmw .ln.hot { background: var(--line); }
.tmw .ln small { color: var(--dim); font-size: 11px; } .tmw .ln .mono { font-size: 11px; color: var(--dim); } .tmw .ln .bad { color: var(--armed); }
.tmw svg.tmi { width: 11px; height: 14px; display: block; overflow: visible; }
</style>`);

const TMSAY = { clip: 'Clipped', input: 'The input dropped out', play: 'Playback dropped out' };
const TM = { on: false, marks: [], open: false, measured: false, live: 0, gone: '', hot: null, zoom: null };
const tmBar = b => { const n = Math.floor(b), q = Math.floor((b - n) * 4); return `${n + 1}.${q + 1}`; };
const tmLen = m => m.k === 'clip' ? (m.at ? `${m.at.length} peaks in ${((m.at[m.at.length - 1][0] - m.b) * 1.89).toFixed(1)} s` : `${m.n === 1 ? 'one sample' : `${m.n || 3} samples`}, ${((m.n || 3) / 48).toFixed(2)} ms`) : m.k === 'input' ? 'silence, 11 ms' : 'the take is whole';
const tmTip = m => `${TMSAY[m.k]} at ${tmBar(m.b)}: ${tmLen(m)}`;
const tmIcon = k => `<svg class="tmi" viewBox="0 0 11 14">${(k === 'clip' ? [[0, 5, 4], [2.5, 3, 8], [5, 0, 14, 1], [7.5, 4, 6], [10, 5.5, 3]] : k === 'input' ? [[0, 3, 8], [2.5, 6.3, 1.4, 1], [4.4, 6.3, 1.4, 1], [6.3, 6.3, 1.4, 1], [10, 3, 8]] : [[0, 4, 6], [2.5, 2, 10], [5, 0, 2, 1], [5, 4, 2, 1], [5, 8, 2, 1], [5, 12, 2, 1], [7.5, 2, 10], [10, 4, 6]]).map(([x, y, h, r]) => `<rect x="${x}" y="${y}" width="1.6" height="${h}" fill="${r ? 'var(--armed)' : 'var(--faint)'}"/>`).join('')}</svg>`;

// The spikes of a place, each at its own time: one sample or a few is all a clip mostly is, a hard strum has some close together.
const tmSpikes = m => m.at || [[m.b, m.up ?? 1]];
// Three looks to choose from. peak: the clipped peak itself is red and nothing is added. edge: that, with a tick on the
// take's upper edge. cap: the peak keeps its colour, and a flat red cap lies where its top was
// cut off, as it does close in.
let TMLOOK = 'cap';
const tmTick = (x, X, y, c, out) => { x.beginPath(); x.roundRect(X - 2.5, y, 5, 4, 1); x.fillStyle = c; x.strokeStyle = c; x.lineWidth = 1; if (out) x.stroke(); else x.fill(); };
function tmSpike(x, C, red, m, r, rec) {
  const strip = r.kind === 'track' && r.h >= 40 && !rec, y0 = r.y + 2, top = r.y + (strip ? 17 : 5), bot = r.y + r.h - (rec ? 6 : 4), mid = (top + bot) / 2, c = C.track(r.t);
  const P = tmSpikes(m).map(([b, up]) => [Math.round(C.bx(b)), up]).filter(([X]) => X > 0 && X < C.W && (!rec || X <= C.bx(S.pos))); if (!P.length) return null;
  if (m.k === 'clip') { // the attack that hit the top, in the track's colour, and its peak in red
    P.forEach(([X, up]) => { x.fillStyle = c; for (let d = -2; d <= 8; d++) { const h = (d < 0 ? .5 + d * .12 : Math.exp(-d / 4)) * (bot - top) / 2; x.fillRect(X + d, mid - h * (up > 0 ? 1 : .7), 1, h * 1.7); } });
    P.forEach(([X, up]) => { const y = up > 0 ? top : bot; if (rec) { x.fillStyle = '#fff'; x.globalAlpha = .55; if (TMLOOK === 'cap') x.fillRect(X - 4, y - 2.5, 9, 5); else x.fillRect(X - 1.5, up > 0 ? top : mid, 4, (bot - top) / 2); x.globalAlpha = 1; }
      x.fillStyle = red; if (TMLOOK === 'cap') x.fillRect(X - 3, y - 1.5, 7, 3); else x.fillRect(X - .5, up > 0 ? top : mid, 2, (bot - top) / 2); }); }
  if (m.k === 'input') P.forEach(([X]) => { x.fillStyle = C.lane; x.fillRect(X - 2, top, 5, bot - top); x.fillStyle = rec ? red : c; x.globalAlpha = rec ? .3 : .18; x.fillRect(X - 2, top, 5, bot - top); x.globalAlpha = 1; x.fillStyle = red; x.fillRect(X - 2, mid - 1, 5, 2); });
  if (m.k === 'play') P.forEach(([X]) => { x.fillStyle = red; for (let y = top; y < bot; y += 4) x.fillRect(X, y, 1, 2); });
  if (TMLOOK === 'edge') P.forEach(([X]) => tmTick(x, X + .5, y0, red, m.k === 'play'));
  return { l: P[0][0] - 6, r: P[P.length - 1][0] + 7, y: y0 };
}
// Close in, where a sample is wider than a pixel: the line of the wave, flat and red where it met the top.
const TMSMP = 90700; // samples in a bar at this tempo
function tmClose(x, C, r, red, c) {
  const y0 = r.y + 17, y1 = r.y + r.h - 4, mid = (y0 + y1) / 2, amp = (y1 - y0) / 2, at = k => { const t = k / 436; return .66 * Math.sin(t * 6.283) + .16 * Math.sin(t * 25.13 + 1) + .07 * Math.sin(t * 69) + .39 * Math.exp(-(((k - 109) / 5) ** 2)); };
  x.fillStyle = C.lane; x.fillRect(0, r.y + 2, C.W, r.h - 4); x.fillStyle = c; x.globalAlpha = .16; x.fillRect(0, r.y + 2, C.W, r.h - 5); x.globalAlpha = .3; x.fillRect(0, r.y + 2, C.W, 14); x.globalAlpha = .4; x.fillRect(0, mid, C.W, 1); x.globalAlpha = 1;
  x.fillStyle = C.text; x.font = '500 11px Inter, sans-serif'; x.fillText('Guitar Left', 6, r.y + 13);
  const px = PXB / TMSMP, k0 = (S.viewStart - TM.zoom) * TMSMP, Y = v => mid - Math.max(-1, Math.min(1, v)) * amp; let a = null, z = null;
  x.strokeStyle = c; x.lineWidth = 1.5; x.beginPath(); for (let k = Math.floor(k0); (k - k0) * px < C.W; k++) { const v = at(k); x.lineTo((k - k0) * px, Y(v)); if (v >= 1) { a ??= k; z = k; } } x.stroke();
  if (a != null) { const X = (a - k0) * px, E = (z - k0) * px; x.fillStyle = red; x.fillRect(X, y0 - 1, E - X, 3);
    if (TMLOOK === 'edge') tmTick(x, (X + E) / 2, r.y + 2, red); }
}

const drawLanesBeforeTm = drawLanes;
drawLanes = () => { // eslint-disable-line no-func-assign
  drawLanesBeforeTm(); win.querySelectorAll('.rowsin > .tmk').forEach(x => x.remove()); if (!TM.on) return;
  const cv = win.querySelector('#lanes'), host = win.querySelector('.rowsin'); if (!cv || !host) return;
  const st = getComputedStyle(win), v = n => st.getPropertyValue(n), x = cv.getContext('2d'), hw = parseInt(v('--hw')), W = cv.clientWidth, C = { W, bx: b => (b - S.viewStart) * PXB, panel: v('--panel'), lane: v('--lane'), text: v('--text'), track: t => v(`--t${t.c}`) }, red = v('--armed');
  if (TM.zoom != null) { const r = S._rows.find(q => q.kind === 'track' && q.t.id === 'gl'); if (r) tmClose(x, C, r, red, v(`--t${r.t.c}`)); return; }
  const mark = (m, i, r, rec) => { const at = tmSpike(x, C, red, m, r, rec); if (!at) return; if (TM.hot === i) { x.strokeStyle = red; x.lineWidth = 1.5; x.beginPath(); x.roundRect(at.l - 2, r.y + 1, at.r - at.l + 4, r.h - 3, 4); x.stroke(); }
    host.insertAdjacentHTML('beforeend', `<span class="tmk" style="left:${hw + at.l}px;top:${at.y}px;width:${at.r - at.l}px" ${tip(tmTip(m))}></span>`); };
  if (S.recording && S.recFrom != null) { const r = S._rows.find(q => q.kind === 'track' && q.t.arm && q.t.kind === 'audio'); if (r) tmComing(S.recFrom, r.t.id).filter(m => m.b < S.pos).forEach(m => mark(m, -1, r, true)); }
  TM.marks.forEach((m, i) => S._rows.filter(r => r.t && r.t.id === m.tid && (r.kind === 'track' || (r.kind === 'lane' && m.lane != null && r.i === m.lane))).forEach(r => {
    const its = r.kind === 'track' ? (LANES[m.tid] ? LANES[m.tid][LANES[m.tid].length - 1].items : ITEMS[m.tid]) : LANES[m.tid][m.lane].items;
    if ((its || []).some(t => t.a <= m.b && t.b > m.b)) mark(m, i, r, false);
  }));
};

const statusPieceBeforeTm = statusPiece;
statusPiece = id => { // eslint-disable-line no-func-assign
  if (!TM.on || id !== 'dropouts') return statusPieceBeforeTm(id);
  const n = S.recording ? TM.live : TM.marks.length; if (!n) return `<button class="pc" data-act="tmopen" ${tip('The last recording: its level, its delay, and each armed input')}>${ic('rec', 's12')}</button>`;
  return `<button class="pc tmc" data-act="tmopen" ${tip(S.recording ? 'This recording has trouble: click for where' : 'The last recording had trouble: click for where')}>${tmIcon('clip')}${n}</button>`;
};

function tmCard() {
  const arm = T.filter(t => t.arm && t.kind === 'audio');
  return `<h6>Armed</h6>${arm.map((t, i) => `<div class="ln"><span class="dot" style="background:${TM.gone && i ? 'var(--armed)' : `var(--t${t.c})`}"></span><span>${esc(t.name)} <small>input ${i + 1} · Helix</small></span>${TM.gone && i ? '<small class="bad">not connected</small>' : `<span class="mono">${i ? '−9.2 dB' : TM.marks.some(m => m.tid === t.id && m.k === 'clip') ? '<span class="bad">clipped</span>' : '−6.1 dB'}</span>`}</div>`).join('')}
    <h6>A take is moved back by</h6><div class="ln"><span></span><span><b style="font-weight:500">${TM.measured ? '12.6 ms' : '12.0 ms'}</b> <small>${TM.measured ? 'measured · the devices report 12.0' : 'as the devices report, not measured'}</small></span>${sbt(TM.measured ? 'Measure again' : 'Measure', false, 'tmmeasure')}</div>
    <h6>The last recording${TM.marks.length ? sbt('Clear the marks', false, 'tmclear') : ''}</h6>${TM.marks.length ? TM.marks.map((m, i) => `<button class="ln ${TM.hot === i ? 'hot' : ''}" data-act="tmgo" data-v="${i}">${tmIcon(m.k)}<span>${TMSAY[m.k]} <small>${esc(m.k === 'clip' ? byId(m.tid).name + ', ' : '')}${tmLen(m)}</small></span><span class="mono">${tmBar(m.b)}</span></button>`).join('') : '<div class="ln"><span></span><small>Nothing went wrong</small></div>'}`;
}
const drawOverlaysBeforeTm = drawOverlays;
drawOverlays = () => { drawOverlaysBeforeTm(); if (!TM.on || !TM.open) return; const d = document.createElement('div'); d.className = 'tmw'; d.innerHTML = tmCard(); win.appendChild(d); }; // eslint-disable-line no-func-assign

Object.assign(ACT2, {
  tmopen: () => { TM.open = !TM.open; render(); },
  tmgo: v => { const m = TM.marks[+v]; TM.hot = +v; S.viewStart = Math.max(0, m.b - 8); render(); },
  tmmeasure: () => { TM.measured = true; S.msg = 'Round trip 12.6 ms: takes are placed with it from now on'; render(); },
  tmclear: () => { TM.marks = []; TM.hot = null; S.msg = 'The marks are gone; ⌘Z brings them back'; render(); },
});
window.addEventListener('pointerdown', e => { if (TM.on && TM.open && win.contains(e.target) && !e.target.closest('.tmw, .tmc, .tmk')) { TM.open = false; win.querySelector('.tmw')?.remove(); } }, true);

// a recording made in the mock clips on the first armed track, one peak and then a hard strum, and drops out once
const tmComing = (a, tid, lane) => [{ tid, lane, b: a + .9, k: 'clip', n: 3 }, { tid, lane, b: a + 2.1, k: 'clip', at: [[a + 2.1, 1], [a + 2.2, -1], [a + 2.33, 1]] }, { tid, lane, b: a + 3.2, k: 'input' }];
const extraTickBeforeTm = extraTick;
extraTick = dt => { extraTickBeforeTm(dt); if (!TM.on || !S.recording || S.recFrom == null) return; const n = tmComing(S.recFrom).filter(m => m.b < S.recTo).length; if (n !== TM.live) { TM.live = n; render(); } }; // eslint-disable-line no-func-assign
const finishRecordingBeforeTm = finishRecording;
finishRecording = () => { // eslint-disable-line no-func-assign
  const a = S.recFrom, b = S.recTo; finishRecordingBeforeTm(); if (!TM.on || a == null || b - a < .5) return;
  const t = T.find(q => q.arm && q.kind === 'audio'); TM.live = 0; TM.hot = null; TM.marks = tmComing(a, t.id, LANES[t.id].length - 1).filter(m => m.b < b);
  const c = TM.marks.filter(m => m.k === 'clip'), h = TM.marks.find(m => m.k === 'input');
  if (c.length) S.msg = [`Clipped ${c.length > 1 ? 'twice, first ' : ''}at bar ${Math.floor(c[0].b) + 1}`, h && `the input dropped out at bar ${Math.floor(h.b) + 1}`, `round trip ${TM.measured ? '12.6 ms, measured' : '12.0 ms, as the devices report'}`].filter(Boolean).join(' · '); render();
};
const resetExtrasBeforeTkm = resetExtras;
resetExtras = () => { resetExtrasBeforeTkm(); Object.assign(TM, { on: false, marks: [], open: false, measured: false, live: 0, gone: '', hot: null, zoom: null }); PXB = 30; }; // eslint-disable-line no-func-assign
const tmDemo = (o, msg) => { calm(); S.recording = S.playing = S._rec = false; S.lower = false; S.loop = false; S.viewStart = 0; S.pos = 18; Object.assign(TM, { on: true }, o); S.msg = msg; };
const TMSET = () => [{ tid: 'gl', b: 4.2, k: 'clip', n: 6 }, { tid: 'gl', b: 7.6, k: 'clip', n: 1, up: -1 }, { tid: 'gl', b: 11.5, k: 'clip', at: [[11.5, 1], [11.62, -1], [11.74, 1], [11.87, 1]] }, { tid: 'gl', b: 13, k: 'input' }, { tid: 'gl', b: 15.5, k: 'play' }];
const tmLook = l => () => { TMLOOK = l; DEMOS.takemarks(); };
Object.assign(DEMOS, {
  takemarkspeak: tmLook('peak'), takemarksedge: tmLook('edge'), takemarkscap: tmLook('cap'),
  takemarks: () => tmDemo({ marks: TMSET() }, 'Clipped 3 times, first at bar 5 · the input dropped out at bar 14 · playback dropped out at bar 16'),
  takemarksclose: () => { tmDemo({ marks: TMSET(), zoom: 4.2 }, 'The first of them, close in: 6 samples lost their top'); PXB = 200000; S.viewStart = 4.2 - .0014; S.pos = 4.2 - .0005; },
  takemarkslist: () => tmDemo({ marks: TMSET(), open: true, hot: 2 }, 'A click on a line shows its place'),
  takemarksrec: () => { tmDemo({}, ''); S.pos = 18; S.playFrom = 18; S.recording = true; S.playing = true; },
  takemarksclean: () => tmDemo({ open: true, measured: true }, 'Peak −6.1 dB · round trip 12.6 ms, measured'),
});
