// The mock of the window, 33: spreading and strumming selected notes in the piano roll (proposal, #strum).
// ⌘⌥-drag on a selected note moves the notes' starts apart or together, each keeping its length, the first or the
// last staying put (as on hits). ⇧-drag on a selected note strums each chord of the selection: the notes that start
// together are offset one after another, low to high when dragged right, high to low when dragged left; their
// ends stay. On a touch screen the demo's buttons choose which of the two a plain drag on a note does.
'use strict';

const STRUM = { touch: null, saved: undefined };
// A chord progression for the demos, in the first Bass item: Em, C, G, D, two beats each, then again.
function strumNotes() {
  const out = [], chords = [[52, 55, 59, 64], [48, 52, 55, 60], [55, 59, 62, 67], [50, 54, 57, 62]];
  for (let o = 0; o < 32; o += 8) chords.forEach((c, k) => c.forEach(p => out.push({ s: o + k * 2, d: 2, p, v: 92, ch: 1 })));
  return out;
}
function strumSetup() {
  DEMOS.editor(); const it = ITEMS.bass[0]; if (STRUM.saved === undefined) STRUM.saved = it.notes || null;
  it.notes = strumNotes(); it.notes.forEach(n => n.sel = n.s < 8);
}
// The chords of a selection: notes that start before the first of the chord has ended, by start.
function strumChords(o) {
  const by = [...o].sort((a, b) => a[1] - b[1]), out = [];
  for (const r of by) { const c = out.at(-1); if (c && r[1] < c.end - 1e-6) c.notes.push(r); else out.push({ notes: [r], end: r[1] + r[3] }); }
  return out.filter(c => c.notes.length > 1).map(c => {
    const up = [...c.notes].sort((a, b) => a[2] - b[2]), at = Math.min(...up.map(r => r[1])), wide = Math.max(...up.map(r => r[1])) - at;
    // the strum it has already: + when the starts climb with the pitch, − when they fall
    const sign = up.at(-1)[1] > up[0][1] ? 1 : up.at(-1)[1] < up[0][1] ? -1 : 0;
    return { up, at, t0: sign * wide, room: Math.min(...up.map(r => r[1] + r[3])) - at - 1 / 16 };
  });
}
const strumMs = beats => Math.round(beats * 60000 / S.bpm);

const edPressBeforeStrum = edPress;
edPress = (mx, my, e) => { // eslint-disable-line no-func-assign
  const touch = e.pointerType === 'touch' && STRUM.touch, G0 = edGeo(), was = G0 && !G0.drum ? G0.N.filter(q => q.sel) : null;
  const spread = (e.metaKey && e.altKey && !e.shiftKey) || touch === 'spread', strum = (e.shiftKey && !e.altKey) || touch === 'strum';
  edPressBeforeStrum(mx, my, e);
  if (!drag || drag.kind !== 'nmove' || drag.G.drum || !(spread || strum)) return;
  const G = drag.G, n = drag.n;
  if (spread) { // ⌘ toggled the note at the press: a note of the selection keeps it, any other is taken alone
    if (was.includes(n)) was.forEach(q => q.sel = true); else { G.N.forEach(q => q.sel = false); n.sel = true; }
    drag.o = G.N.filter(q => q.sel).map(q => [q, q.s, q.p, q.d]);
    if (drag.o.length < 2) return drawEditor(); // one note: an ⌥-drag, a copy
    const first = Math.min(...drag.o.map(r => r[1])), last = Math.max(...drag.o.map(r => r[1]));
    if (first === last) { drag.kind = 'none'; setMsg('The selected notes all start together: nothing to spread (⇧-drag strums them)'); return drawEditor(); }
    Object.assign(drag, { kind: 'nspread', anchor: Math.abs(n.s - first) < 1e-6 ? last : first, from: n.s });
    setMsg('Spreading the starts: each note keeps its length; the line marks the start that stays');
  } else {
    drag.chords = strumChords(drag.o); drag.kind = 'nstrum';
    if (!drag.chords.length) { drag.kind = 'none'; setMsg('No chord in the selection: notes that start together are strummed'); return drawEditor(); }
    setMsg(`Strumming ${drag.chords.length === 1 ? 'the chord' : drag.chords.length + ' chords'}: right is low to high, left high to low; the ends stay`);
  }
  drawEditor();
};

const edDragBeforeStrum = edDrag;
edDrag = (d, e) => { // eslint-disable-line no-func-assign
  if (d.kind === 'none') return;
  if (d.kind !== 'nspread' && d.kind !== 'nstrum') return edDragBeforeStrum(d, e);
  const G = d.G, r = G.cv.getBoundingClientRect(), dt = (e.clientX - d.x) / G.ppb; d.lx = e.clientX - r.left; d.ly = e.clientY - r.top;
  G.cv.style.cursor = 'grabbing';
  if (d.kind === 'nspread') {
    // ⌘ is part of the gesture: the pressed note's start goes on the grid once ⌘ is let go (⌥ still down)
    const grid = edGrid(G), raw = d.from + dt, to = e.metaKey && e.pointerType !== 'touch' ? raw : Math.round((G.s0 + raw) / grid) * grid - G.s0;
    const f = clamp((to - d.anchor) / (d.from - d.anchor), 1 / 64, 64);
    d.o.forEach(([q, s]) => { q.s = Math.max(0, d.anchor + (s - d.anchor) * f); });
    d.label = `×${f.toFixed(2)} · ${beatText(G.s0 + d.n.s)}`;
  } else {
    // 2 ms a point at any zoom: a strum is tens of milliseconds, a few points of the pointer
    let shown = 0; const dts = (e.clientX - d.x) * 2 * S.bpm / 60000;
    d.chords.forEach(c => {
      const t = clamp(c.t0 + dts, -c.room, c.room), m = c.up.length; shown = t;
      c.up.forEach(([q, s, , len], k) => { const end = s + len; q.s = c.at + Math.abs(t) * (t >= 0 ? k : m - 1 - k) / (m - 1); q.d = end - q.s; });
    });
    d.label = Math.abs(shown) < 1e-3 ? 'Together' : `Strum ${shown > 0 ? 'low to high' : 'high to low'} · ${strumMs(Math.abs(shown))} ms`;
  }
  drawEditor();
};

// The line at the start that stays while spreading.
const drawEditorBeforeStrum = drawEditor;
drawEditor = () => { // eslint-disable-line no-func-assign
  drawEditorBeforeStrum();
  if (!drag || drag.kind !== 'nspread' || !drag.G) return;
  const G = edGeo(); if (!G) return; const x = G.cv.getContext('2d'), dpr = window.devicePixelRatio || 1, X = Math.round(G.bxb(G.s0 + drag.anchor)) + .5;
  x.setTransform(dpr, 0, 0, dpr, 0, 0); x.strokeStyle = col('--accent'); x.setLineDash([3, 3]); x.lineWidth = 1;
  x.beginPath(); x.moveTo(X, G.gy); x.lineTo(X, G.gy + G.gh); x.stroke(); x.setLineDash([]);
};

Object.assign(DEMOS, {
  spreadnotes: () => { strumSetup(); STRUM.touch = 'spread'; ITEMS.bass[0].notes.forEach(n => n.sel = n.s < 4);
    S.msg = '⌘⌥-drag the second chord right or left: the starts move apart or together, the first chord stays (by touch: a drag on a note)'; },
  strumnotes: () => { strumSetup(); STRUM.touch = 'strum';
    S.msg = '⇧-drag a selected note right: each chord is strummed low to high; left: high to low (by touch: a drag on a note)'; },
  strummed: () => { strumSetup(); STRUM.touch = 'strum'; const it = ITEMS.bass[0];
    strumChords(it.notes.filter(n => n.sel).map(q => [q, q.s, q.p, q.d])).forEach((c, i) => { const t = (i % 2 ? -1 : 1) * .125, m = c.up.length;
      c.up.forEach(([q, s, , len], k) => { const end = s + len; q.s = c.at + Math.abs(t) * (t >= 0 ? k : m - 1 - k) / (m - 1); q.d = end - q.s; }); });
    S.msg = `Strummed: ${strumMs(.125)} ms each, down then up; a ⇧-drag back to the start puts a chord together again`; },
});
const resetExtrasStrum = resetExtras;
resetExtras = () => { resetExtrasStrum(); STRUM.touch = null; if (STRUM.saved !== undefined) { ITEMS.bass[0].notes = STRUM.saved || undefined; STRUM.saved = undefined; } };
