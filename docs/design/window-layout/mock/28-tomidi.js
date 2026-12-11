// The mock of the window, 28: an audio item's notes to MIDI (proposal, #tomidi). The notes are those the Editor's
// Pitch view finds in a line that plays one note at a time (a voice, a lead, a bass), with the cuts and
// corrections made there. A sheet says what it found; Make puts a MIDI item at the same place on a new track
// under the audio's, with no instrument yet.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.tmsheet { display: grid; gap: 8px; padding: 10px 12px; font-size: 11px; }
.tmsheet .tmsrc { color: var(--dim); }
.tmsheet .tmsrc b { color: var(--text); font-weight: 600; }
.tmpic { display: block; width: 100%; height: 96px; background: var(--groove); border-radius: 4px; }
.tmsheet .rrow { display: grid; grid-template-columns: 78px 1fr; align-items: center; gap: 6px; }
.tmsheet .rrow > span { color: var(--dim); }
.tmsheet .rrow > div { display: flex; gap: 3px; flex-wrap: wrap; }
.tmsheet .rrow .sbt { height: 20px; font-size: 10.5px; padding: 0 8px; }
.tmsheet .tmnote { color: var(--faint); font-size: 10.5px; }
.tmsheet .tmgo { display: flex; gap: 6px; justify-content: flex-end; }
.tmsheet .tmgo .sbt { height: 22px; padding: 0 12px; }
</style>`);

// a sung line over Vocal take 3 (bars 8 to 18, 40 beats), in E minor: [start beat, length, pitch, level dB, bend]
const TM_LINE = [
  [0, 1.5, 64, -8, 0], [1.5, .5, 67, -10, 0], [2, 2, 71, -6, .3], [4.5, 1, 69, -9, 0], [5.5, .5, 67, -12, 0], [6, 1.75, 66, -8, .2],
  [8, 1, 64, -9, 0], [9, 1, 67, -8, 0], [10, 3, 69, -5, .4], [13.5, .5, 71, -10, 0], [14, 1.5, 72, -7, .2],
  [16, 1, 71, -9, 0], [17, 1, 69, -9, 0], [18, 1.5, 67, -10, 0], [19.5, .5, 66, -13, 0], [20, 3.5, 64, -6, .5],
  [24.5, 1, 64, -9, 0], [25.5, .5, 66, -12, 0], [26, 1, 67, -8, 0], [27, 1, 71, -7, 0], [28, 2, 74, -4, .3], [30.5, 1.5, 72, -8, .2],
  [32, 1, 71, -9, 0], [33, 1, 69, -9, 0], [34, 2, 67, -8, .2], [36.5, 3, 64, -6, .5],
];
const TM_KEY = [4, 6, 7, 9, 11, 0, 2]; // E minor, from the Key lane at bar 9
// the notes as they would land: velocity from each note's level, or one velocity; a bend line when asked
function tmNotes(o) {
  return TM_LINE.map(([s, d, p, db, bend]) => ({ s, d, p, v: o.vel === 0 ? Math.round(Math.max(20, Math.min(127, 127 + db * 5))) : 96, bend: o.bend ? bend : 0 }));
}
S.tm = null;
function tmPicture(o) {
  const N = tmNotes(o), W = 300, H = 96, lo = 62, hi = 76, x = s => 4 + s / 40 * (W - 8), y = p => 6 + (hi - p) / (hi - lo) * (H - 18);
  // the sung pitch under the notes, faint: what the Pitch view shows
  let sung = ''; TM_LINE.forEach(([s, d, p, , b]) => { const pts = []; for (let k = 0; k <= 12; k++) { const t = s + d * k / 12, wob = b ? Math.sin(k * 1.4) * b * .8 : 0, scoop = k < 2 ? -(2 - k) * .35 : 0; pts.push(`${x(t).toFixed(1)} ${(y(p + wob + scoop) + 3).toFixed(1)}`); } sung += `<path d="M${pts.join(' L')}" fill="none" stroke="var(--faint)" stroke-width="1"/>`; });
  const notes = N.map(n => `<rect x="${x(n.s).toFixed(1)}" y="${y(n.p).toFixed(1)}" width="${Math.max(2, x(n.s + n.d) - x(n.s) - 1).toFixed(1)}" height="6" rx="1.5" fill="var(--t0)" opacity="${(.35 + .65 * n.v / 127).toFixed(2)}"/>` +
    (n.bend ? `<path d="M${x(n.s + .3).toFixed(1)} ${(y(n.p) + 3).toFixed(1)} q2 -3 4 0 t4 0 t4 0 t4 0" fill="none" stroke="var(--text)" stroke-width=".8" opacity=".7"/>` : '')).join('');
  const bars = [0, 4, 8, 12, 16, 20, 24, 28, 32, 36].map(b => `<line x1="${x(b * 1)}" x2="${x(b)}" y1="0" y2="${H - 12}" stroke="var(--line)" stroke-width="${b % 8 ? .5 : 1}"/>`).join('');
  return `<svg class="tmpic" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-label="The notes found, over the sung pitch">${bars}${sung}${notes}<text class="gt" x="4" y="${H - 2}">bar 9</text><text class="gt" x="${W - 4}" y="${H - 2}" text-anchor="end">bar 18</text><text class="gt" x="${W - 4}" y="10" text-anchor="end">E4 – D5</text></svg>`;
}
function renderToMidi() {
  const o = S.tm, row = (n, opts, k, why) => `<div class="rrow"><span>${n}</span><div>${opts.map((x, i) => sbt(x, o[k] === i, 'tmset', k + ':' + i, why ? tip(why[i]) : '')).join('')}</div></div>`;
  return `<div class="tmsheet">
    <div class="tmsrc">From <b>Vocal take 3</b> · ${TM_LINE.length} notes, E4 to D5, one at a time</div>
    ${tmPicture(o)}
    ${row('Velocity', ['From how loud', 'All 96'], 'vel', ['Each note as loud as it was sung: louder sung, higher velocity', 'Every note the same velocity'])}
    ${row('Bends', ['Off', 'As pitch bend'], 'bend', ['Each note on its row, nothing between', 'Scoops, slides and vibrato as pitch bend, ±2 semitones'])}
    <div class="tmnote">The notes the Pitch view shows, with its cuts and corrections: fix one there first and it comes out fixed. Chords give their loudest note only.</div>
    <div class="tmgo">${sbt('Cancel', false, 'tmclose')}${sbt('Make the MIDI item', true, 'tmmake')}</div></div>`;
}
const TM_TRACK = { id: 'vnotes', name: 'Vocal take 3 notes', c: 0, kind: 'midi', parent: null, input: 'MIDI', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' };
function tmMake() {
  const o = S.tm, to = 'vnotes';
  levels.vnotes = levels.vnotes || { l: 0, r: 0, tl: 0 };
  if (!byId('vnotes')) T.splice(T.findIndex(t => t.id === 'vox') + 1, 0, { ...TM_TRACK });
  const it = mk(8, 18, 'Vocal take 3 notes', 6, { notes: tmNotes(o).map(({ s, d, p, v }) => ({ s, d, p, v })) });
  ITEMS[to] = [it];
  S.tm = null; S.sel = new Set([to]); S.pathSel = new Set([to]);
  S.msg = `${TM_LINE.length} notes from “Vocal take 3” on a new track under it: choose its instrument in the header — one undo step`;
  return to;
}
MENUS.item.splice(MENUS.item.indexOf('Render items in place') + 1, 0, 'Notes to MIDI…');
MACT['Notes to MIDI…'] = 'tmopen';
Object.assign(ACT2, {
  tmopen: () => { closeFloats(); S.tm = { x: 520, y: 150, vel: 0, bend: 0 }; render(); },
  tmset: v => { const [k, i] = v.split(':'); S.tm[k] = +i; render(); },
  tmclose: () => { S.tm = null; render(); },
  tmmake: () => { tmMake(); render(); },
});
{
  const closeWas = ACT2.owclose;
  ACT2.owclose = v => { if (v === 'tomidi') { S.tm = null; return render(); } closeWas(v); };
  const drawWas = drawWindows;
  drawWindows = () => { drawWas(); if (S.tm) owin('tomidi', 'Notes to MIDI', S.tm, 360, 300, renderToMidi(), 'task'); };
}
const resetExtrasTm = resetExtras;
resetExtras = () => { resetExtrasTm(); S.tm = null; const i = T.findIndex(t => t.id === 'vnotes'); if (i >= 0) T.splice(i, 1); delete ITEMS.vnotes; };

Object.assign(DEMOS, {
  tomidi: () => { calm(); S.playing = false; S.recording = false; desel(); ITEMS.vox[0].sel = true; S.sel = new Set(['vox']); ACT2.tmopen(); S.msg = 'Right click an audio item › Notes to MIDI…: the notes the Pitch view finds, as MIDI'; },
  tomidibends: () => { DEMOS.tomidi(); S.tm.bend = 1; S.msg = 'As pitch bend: the scoops and the vibrato come along, each note still on its row'; },
  tomididone: () => { calm(); S.playing = false; S.recording = false; desel(); S.tm = { vel: 0, bend: 0 }; const to = tmMake(); openEditor(to, 0); },
});
