// The mock of the window, 33: strumming selected notes in the piano roll (#strum). ⇧-drag on the start of a selected
// note strums each chord of the selection: the notes that start together are offset one after another, low to high
// when dragged right, high to low when dragged left; their ends stay. ⇧-drag on an end does the same to the ends,
// the starts staying. On a touch screen, after the demo's buttons, a plain drag on a note's start or end strums.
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
// The chords of a selection: notes that start before the first of the chord has ended, by start. For the ends, at is
// the earliest end and room how far the ends can spread without passing a note's start.
function strumChords(o, which = 'start') {
  const by = [...o].sort((a, b) => a[1] - b[1]), out = [];
  for (const r of by) { const c = out.at(-1); if (c && r[1] < c.end - 1e-6) c.notes.push(r); else out.push({ notes: [r], end: r[1] + r[3] }); }
  return out.filter(c => c.notes.length > 1).map(c => {
    const up = [...c.notes].sort((a, b) => a[2] - b[2]), edge = r => which === 'start' ? r[1] : r[1] + r[3];
    const at = Math.min(...up.map(edge)), wide = Math.max(...up.map(edge)) - at;
    // the strum it has already: + when the edges climb with the pitch, − when they fall
    const sign = edge(up.at(-1)) > edge(up[0]) ? 1 : edge(up.at(-1)) < edge(up[0]) ? -1 : 0;
    const room = which === 'start' ? Math.min(...up.map(r => r[1] + r[3])) - at - 1 / 16 : 4;
    return { up, at, t0: sign * wide, room };
  });
}
const strumMs = beats => Math.round(beats * 60000 / S.bpm);

const edPressBeforeStrum = edPress;
edPress = (mx, my, e) => { // eslint-disable-line no-func-assign
  const strum = (e.shiftKey && !e.altKey) || (e.pointerType === 'touch' && STRUM.touch === 'strum');
  edPressBeforeStrum(mx, my, e);
  if (!strum || !drag || drag.G.drum || (drag.kind !== 'nstart' && drag.kind !== 'nresize')) return;
  drag.which = drag.kind === 'nstart' ? 'start' : 'end'; drag.chords = strumChords(drag.o, drag.which); drag.kind = 'nstrum';
  if (!drag.chords.length) { drag.kind = 'none'; setMsg('No chord in the selection: notes that start together are strummed'); return drawEditor(); }
  setMsg(`Strumming the ${drag.which === 'start' ? 'starts' : 'ends'} of ${drag.chords.length === 1 ? 'the chord' : drag.chords.length + ' chords'}: right is low to high, left high to low`);
  drawEditor();
};
// One chord's edge put at t: + low to high, − high to low, |t| from the first to the last, evenly between.
function strumPut(c, t, which) {
  const m = c.up.length;
  c.up.forEach(([q, s, , len], k) => { const off = Math.abs(t) * (t >= 0 ? k : m - 1 - k) / (m - 1);
    if (which === 'start') { const end = s + len; q.s = c.at + off; q.d = end - q.s; } else { q.s = s; q.d = c.at + off - s; } });
}

const edDragBeforeStrum = edDrag;
edDrag = (d, e) => { // eslint-disable-line no-func-assign
  if (d.kind === 'none') return;
  if (d.kind !== 'nstrum') return edDragBeforeStrum(d, e);
  const G = d.G, r = G.cv.getBoundingClientRect(); d.lx = e.clientX - r.left; d.ly = e.clientY - r.top;
  // 2 ms a point at any zoom: a strum is tens of milliseconds, a few points of the pointer
  let shown = 0; const dts = (e.clientX - d.x) * 2 * S.bpm / 60000;
  d.chords.forEach(c => { const t = clamp(c.t0 + dts, -c.room, c.room); shown = t; strumPut(c, t, d.which); });
  d.label = Math.abs(shown) < 1e-3 ? 'Together' : `Strum ${shown > 0 ? 'low to high' : 'high to low'} · ${strumMs(Math.abs(shown))} ms`;
  drawEditor();
};

Object.assign(DEMOS, {
  strumnotes: () => { strumSetup(); STRUM.touch = 'strum';
    S.msg = '⇧-drag the start of a selected note right: each chord is strummed low to high; left: high to low (by touch: drag a start)'; },
  strummed: () => { strumSetup(); STRUM.touch = 'strum'; const it = ITEMS.bass[0];
    strumChords(it.notes.filter(n => n.sel).map(q => [q, q.s, q.p, q.d])).forEach((c, i) => strumPut(c, (i % 2 ? -1 : 1) * .125, 'start'));
    S.msg = `Strummed: ${strumMs(.125)} ms each, down then up; a ⇧-drag back puts a chord together again`; },
});
const resetExtrasStrum = resetExtras;
resetExtras = () => { resetExtrasStrum(); STRUM.touch = null; if (STRUM.saved !== undefined) { ITEMS.bass[0].notes = STRUM.saved || undefined; STRUM.saved = undefined; } };
