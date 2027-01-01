// The mock of the window, 64: touching up a clip or a dropout (proposal, #touchup), on the marks and the list of
// part 53. A mark has `done` once it is touched up: its peak is the take's own colour again and its tick grey. Close in
// (`TU.kind`) the line Moody drew lies over what was recorded: a peak rounded off again, a hole filled, a tap taken out.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.win .tmw .ln.tul { grid-template-columns: 14px 1fr auto 84px; cursor: pointer; } .win .tmw .ln.tul:hover { background: var(--line); }
.tmw .ln.tul .sbt { justify-self: end; } .tmw .ln.tul .fine { justify-self: end; color: var(--faint); font-size: 11px; }
.tmw h6 .tuall { margin-left: auto; display: flex; gap: 6px; } .win .tmw h6 .tuall button { margin-left: 0; }
</style>`);

const TU = { on: false, kind: '', done: false, long: false };
const tuCan = m => m.k !== 'play' && !m.long;
const tuBar = b => { const n = Math.floor(b); return `bar ${n + 1}`; };

// A take seen from afar: what is touched up has its own colour again, with a grey tick.
const tmSpikeBeforeTu = tmSpike;
tmSpike = (x, C, red, m, r, rec) => { // eslint-disable-line no-func-assign
  if (!m.done) return tmSpikeBeforeTu(x, C, red, m, r, rec);
  const c = C.track(r.t); if (m.k === 'clip') return tmSpikeBeforeTu(x, C, c, m, r, rec) && tuTicks(x, C, m, r);
  const P = tmSpikes(m).map(([b]) => Math.round(C.bx(b))).filter(X => X > 0 && X < C.W); return P.length ? tuTicks(x, C, m, r) : null;
};
function tuTicks(x, C, m, r) {
  const grey = getComputedStyle(win).getPropertyValue('--faint'), P = tmSpikes(m).map(([b]) => Math.round(C.bx(b))).filter(X => X > 0 && X < C.W);
  P.forEach(X => tmTick(x, X + .5, r.y + 2, grey)); return { l: P[0] - 6, r: P[P.length - 1] + 7, y: r.y + 2 };
}

// Close in. `at` is the sound as it was played, `got` what was recorded of it, from sample `a` to `z`.
const TUK = {
  peak: { px: 200000, a: 103, z: 116, mid: 109, at: k => { const t = k / 436; return .66 * Math.sin(t * 6.283) + .16 * Math.sin(t * 25.13 + 1) + .07 * Math.sin(t * 69) + .62 * Math.exp(-(((k - 109) / 9) ** 2)); }, got: v => Math.min(1, v) },
  hole: { px: 72000, a: 0, z: 528, mid: 264, at: k => .62 * Math.sin(k / 31) * (1 - .0002 * k) + .2 * Math.sin(k / 14 + 1) + .06 * Math.sin(k / 5), got: () => 0 },
  tap: { px: 130000, a: -14, z: 34, mid: 10, at: k => .42 * Math.sin(k / 44 + .6) + .12 * Math.sin(k / 17), got: (v, k) => v + .95 * Math.exp(-Math.max(0, k) / 9) * Math.sin(k / 2.1 + .6) * (k < -6 ? 0 : 1) },
};
const tmCloseBeforeTu = tmClose;
tmClose = (x, C, r, red, c) => { // eslint-disable-line no-func-assign
  if (!TU.kind) return tmCloseBeforeTu(x, C, r, red, c);
  const K = TUK[TU.kind], st = getComputedStyle(win), y0 = r.y + 17, y1 = r.y + r.h - 3, mid = (y0 + y1) / 2, amp = (y1 - y0) / 2 * .7, px = PXB / TMSMP, k0 = (S.viewStart - TM.zoom) * TMSMP, X = k => (k - k0) * px, Y = v => mid - v * amp, a = X(K.a), z = X(K.z);
  x.fillStyle = C.lane; x.fillRect(0, r.y + 2, C.W, r.h - 4); x.fillStyle = c; x.globalAlpha = .16; x.fillRect(0, r.y + 2, C.W, r.h - 5); x.globalAlpha = .3; x.fillRect(0, r.y + 2, C.W, 14); x.globalAlpha = .4; x.fillRect(0, mid, C.W, 1); x.globalAlpha = 1;
  x.fillStyle = C.text; x.font = '500 11px Inter, sans-serif'; x.fillText('Guitar Left', 6, r.y + 13);
  const line = (from, to, f, ink, w, dash = []) => { x.strokeStyle = ink; x.lineWidth = w; x.setLineDash(dash); x.beginPath(); for (let k = from; k <= to; k++) x.lineTo(X(k), Y(f(k))); x.stroke(); x.setLineDash([]); };
  const end = Math.ceil(k0 + C.W / px), got = k => K.got(K.at(k), k);
  if (TU.kind === 'peak') { x.strokeStyle = st.getPropertyValue('--faint'); x.globalAlpha = .5; x.setLineDash([2, 4]); x.beginPath(); x.moveTo(0, Y(1)); x.lineTo(C.W, Y(1)); x.stroke(); x.setLineDash([]); x.globalAlpha = 1; }
  line(Math.floor(k0), K.a, K.at, c, 1.5); line(K.z, end, K.at, c, 1.5);
  if (TU.kind === 'tap' && !TU.done) { const s = [X(-60), X(70)]; x.fillStyle = st.getPropertyValue('--accent'); x.globalAlpha = .18; x.fillRect(s[0], r.y + 2, s[1] - s[0], r.h - 4); x.globalAlpha = 1; }
  if (TU.done) { line(K.a, K.z, got, red, 1, [2, 3]); line(K.a, K.z, K.at, C.text, 2); } else line(K.a, K.z, got, TU.kind === 'tap' ? c : red, TU.kind === 'tap' ? 1.5 : 2.5);
  if (TU.kind !== 'tap' || TU.done) tmTick(x, (a + z) / 2, r.y + 2, TU.done ? st.getPropertyValue('--faint') : red);
};

// The list: a button on each place that can be touched up, and one for all of them.
const tmCardBeforeTu = tmCard;
tmCard = () => { // eslint-disable-line no-func-assign
  const before = tmCardBeforeTu(); if (!TU.on) return before;
  const can = TM.marks.filter(tuCan), left = can.filter(m => !m.done).length;
  const says = m => m.done ? (m.k === 'clip' ? 'peak drawn round again' : m.k === 'tap' ? 'taken out' : 'filled in') : m.long ? 'silence, 140 ms' : tmLen(m);
  const ends = (m, i) => m.k === 'play' ? '<span class="fine">nothing to do</span>' : m.long ? '<span class="fine">too long</span>' : sbt(m.done ? 'As recorded' : 'Touch up', false, 'tuone', i);
  return before.slice(0, before.indexOf('<h6>The last recording')) + `<h6>The last recording<span class="tuall">${can.length ? sbt(left ? 'Touch up all' : 'All as recorded', false, 'tuall') : ''}${sbt('Clear the marks', false, 'tmclear')}</span></h6>` +
    TM.marks.map((m, i) => `<div class="ln tul ${TM.hot === i ? 'hot' : ''}" data-act="tugo" data-v="${i}">${tmIcon(m.k)}<span>${TMSAY[m.k]} <small>${says(m)}</small></span><span class="mono">${tmBar(m.b)}</span>${ends(m, i)}</div>`).join('');
};

// The count is of what is left to look at.
const statusPieceBeforeTu = statusPiece;
statusPiece = id => { // eslint-disable-line no-func-assign
  if (!TU.on || id !== 'dropouts') return statusPieceBeforeTu(id);
  const all = TM.marks; TM.marks = all.filter(m => !m.done); const s = statusPieceBeforeTu(id); TM.marks = all; return s;
};

const tuSaid = m => m.done ? `${m.k === 'clip' ? 'The clipped peak' : 'The dropout'} in ${tuBar(m.b)} is touched up; ⌘Z or As recorded brings back what was recorded` : `As it was recorded, in ${tuBar(m.b)}`;
Object.assign(ACT2, {
  tuone: v => { const m = TM.marks[+v]; m.done = !m.done; TM.hot = +v; if (TU.kind) TU.done = m.done; S.msg = tuSaid(m); render(); },
  tuall: () => { const can = TM.marks.filter(tuCan), to = can.some(m => !m.done); can.forEach(m => { m.done = to; }); if (TU.kind) TU.done = to; S.msg = to ? `${can.length} places touched up, as one undo step` : 'The take as it was recorded'; render(); },
  tugo: v => { TM.hot = +v; if (TM.zoom == null) S.viewStart = Math.max(0, TM.marks[+v].b - 8); render(); },
  tutap: () => { TU.done = true; S.msg = 'The range is touched up: 1.3 ms drawn again from what is around it'; closeFloats(); render(); },
});

const resetExtrasBeforeTu = resetExtras;
resetExtras = () => { resetExtrasBeforeTu(); Object.assign(TU, { on: false, kind: '', done: false, long: false }); }; // eslint-disable-line no-func-assign
const TUSET = () => [...TMSET().slice(0, 4), { tid: 'gl', b: 15.5, k: 'play' }, { tid: 'gl', b: 17, k: 'input', long: true }];
const tuClose = (kind, done) => { const K = TUK[kind], i = kind === 'hole' ? 3 : 0, marks = TUSET(); marks[i].done = done;
  tmDemo({ marks: kind === 'tap' ? [] : marks, open: kind !== 'tap', hot: i, zoom: 4.2 }, ''); Object.assign(TU, { on: true, kind, done }); PXB = K.px; S.viewStart = 4.2 + (K.mid - 515 * TMSMP / K.px) / TMSMP; S.pos = S.viewStart + 20 / K.px; };
Object.assign(DEMOS, {
  touchup: () => { tmDemo({ marks: TUSET(), open: true }, 'Press Touch up on a line, or Touch up all'); TU.on = true; },
  touchuppeak: () => { tuClose('peak', true); S.msg = 'The thick line is what Moody drew, dotted red what was recorded: press As recorded to compare'; },
  touchuphole: () => { tuClose('hole', true); S.msg = '11 ms filled from the sound on both sides: press As recorded to compare'; },
  touchuprange: () => { tuClose('tap', false); S.msg = 'A tap against the strings, selected with the range'; setTimeout(() => { if (TU.kind !== 'tap' || TU.done) return; const cv = win.querySelector('#lanes').getBoundingClientRect(), w = win.getBoundingClientRect(); menu(cv.left - w.left + 540, 330, [{ h: 'Range' }, { n: 'Touch up the range', act: 'tutap' }, '-', { n: 'Split items at the range', act: 'toast', v: 'Splits at both ends' }, { n: 'Mute the range', act: 'toast', v: 'Mutes it' }]); }, 120); },
  touchupdone: () => { tmDemo({ marks: TUSET().map(m => ({ ...m, done: tuCan(m) })), open: true }, '4 places touched up, as one undo step'); TU.on = true; },
});
