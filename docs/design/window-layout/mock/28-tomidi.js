// The mock of the window, 28: an audio item's notes to MIDI (proposal, #tomidi). Of a line that plays one note at a
// time (a voice, a lead, a bass) the notes are those the Editor's Pitch view finds, with the cuts and corrections
// made there; of chords (a strummed guitar, a piano) a small network finds the notes played together, and the sheet
// asks how many to keep. The sheet says what it found; Make puts a MIDI item at the same place on a new track under
// the audio's, with no instrument yet.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
div:has(> .ob > .tmsheet) .where { display: none; }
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
// chords over Guitar Left (bars 2 to 18, 64 beats), in E minor: Em, C, G, D, a bar each, strummed on 1 and 3.
// [start beat, length, pitch, level dB, bend, how sure], with a few overtones heard as notes, which are less sure
const TM_CHORDS = (() => {
  const out = [], bars = [[40, 47, 52, 55, 59], [48, 52, 55, 60, 64], [43, 50, 55, 59, 67], [50, 57, 62, 66]];
  for (let bar = 0; bar < 16; bar++) [0, 2].forEach(on => {
    const c = bars[bar % 4], s = bar * 4 + on;
    c.forEach((p, i) => out.push([s + i * .03, 1.9, p, -6 - i * 1.5 - on, 0, (bar * 5 + on + i * 3) % 11 === 0 ? .55 : .85]));
    if ((bar + on) % 3 === 0) out.push([s + .05, .6, c[1] + 24, -20, 0, .3]);
  });
  return out;
})();
const TM_SURE = [.7, .5, .2]; // Fewer, Normal, More: the least sure a note may be
// what the sheet looks at: the item, the notes heard one at a time and several at once, its beats and its bars
const TM_SRC = {
  vox: { a: 8, b: 18, beats: 40, c: 0, name: 'Vocal take 3', one: TM_LINE, many: TM_LINE.map(n => [...n.slice(0, 5), .85]) },
  gl: { a: 2, b: 18.5, beats: 66, c: 2, name: 'Guitar Left', one: TM_CHORDS.filter((n, i, all) => n[5] > .4 && !all.some(m => m[3] > n[3] && Math.abs(m[0] - n[0]) < .5)).map(n => n.slice(0, 5)), many: TM_CHORDS },
};
// the notes as they would land: velocity from each note's level, or one velocity; a bend line when asked
function tmNotes(o) {
  const src = TM_SRC[o.src], heard = o.hear ? src.many.filter(n => n[5] >= TM_SURE[o.keep]) : src.one;
  return heard.map(([s, d, p, db, bend]) => ({ s, d, p, v: o.vel === 0 ? Math.round(Math.max(20, Math.min(127, 127 + db * 5))) : 96, bend: o.bend && !o.hear ? bend : 0 }));
}
const tmRange = N => { const p = N.map(n => n.p), name = k => 'C C# D D# E F F# G G# A A# B'.split(' ')[k % 12] + (Math.floor(k / 12) - 1); return [name(Math.min(...p)), name(Math.max(...p))]; };
S.tm = null;
function tmPicture(o) {
  const src = TM_SRC[o.src], N = tmNotes(o), W = 300, H = 96, lo = Math.min(...src.many.map(n => n[2])) - 2, hi = Math.max(...src.many.map(n => n[2])) + 2;
  const x = s => 4 + s / src.beats * (W - 8), y = p => 13 + (hi - p) / (hi - lo) * (H - 31), h = Math.max(2, Math.min(6, (H - 31) / (hi - lo) * .9));
  // one at a time, the sung pitch under the notes, faint: what the Pitch view shows
  let sung = ''; if (!o.hear) src.one.forEach(([s, d, p, , b]) => { const pts = []; for (let k = 0; k <= 12; k++) { const t = s + d * k / 12, wob = b ? Math.sin(k * 1.4) * b * .8 : 0, scoop = k < 2 ? -(2 - k) * .35 : 0; pts.push(`${x(t).toFixed(1)} ${(y(p + wob + scoop) + h / 2).toFixed(1)}`); } sung += `<path d="M${pts.join(' L')}" fill="none" stroke="var(--faint)" stroke-width="1"/>`; });
  // several at once, what was heard and is not kept, as outlines
  else sung = src.many.filter(n => n[5] < TM_SURE[o.keep]).map(([s, d, p]) => `<rect x="${x(s).toFixed(1)}" y="${y(p).toFixed(1)}" width="${Math.max(3, x(s + d) - x(s) - 1).toFixed(1)}" height="${h.toFixed(1)}" fill="none" stroke="var(--dim)" stroke-width=".7"/>`).join('');
  const notes = N.map(n => `<rect x="${x(n.s).toFixed(1)}" y="${y(n.p).toFixed(1)}" width="${Math.max(2, x(n.s + n.d) - x(n.s) - 1).toFixed(1)}" height="${h.toFixed(1)}" rx="${(h / 4).toFixed(1)}" fill="var(--t${src.c})" opacity="${(.35 + .65 * n.v / 127).toFixed(2)}"/>` +
    (n.bend ? `<path d="M${x(n.s + .3).toFixed(1)} ${(y(n.p) + 3).toFixed(1)} q2 -3 4 0 t4 0 t4 0 t4 0" fill="none" stroke="var(--text)" stroke-width=".8" opacity=".7"/>` : '')).join('');
  let bars = ''; for (let b = 0; b < src.beats; b += 4) bars += `<line x1="${x(b)}" x2="${x(b)}" y1="0" y2="${H - 12}" stroke="var(--line)" stroke-width="${b % 8 ? .5 : 1}"/>`;
  const [from, to] = tmRange(N);
  return `<svg class="tmpic" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-label="The notes found">${bars}${sung}${notes}<text class="gt" x="4" y="${H - 2}">bar ${Math.floor(src.a) + 1}</text><text class="gt" x="${W - 4}" y="${H - 2}" text-anchor="end">bar ${Math.floor(src.b)}</text><text class="gt" x="${W - 4}" y="10" text-anchor="end">${from} – ${to}</text></svg>`;
}
function renderToMidi() {
  const o = S.tm, N = tmNotes(o), [from, to] = tmRange(N);
  const row = (n, opts, k, why, off) => `<div class="rrow"><span>${n}</span><div>${opts.map((x, i) => sbt(x, o[k] === i, 'tmset', k + ':' + i, (why ? tip(why[i]) : '') + (off ? ' aria-disabled="true"' : ''))).join('')}</div></div>`;
  return `<div class="tmsheet">
    <div class="tmsrc">From <b>${TM_SRC[o.src].name}</b> · ${N.length} notes, ${from} to ${to}</div>
    ${tmPicture(o)}
    ${row('It plays', ['One note at a time', 'Several at once'], 'hear', ['A voice, a lead, a bass: the notes the Pitch view shows', 'Chords and picking: a guitar, a piano'])}
    ${o.hear ? row('Keep', ['Fewer', 'Normal', 'More'], 'keep', ['Only the notes heard most surely', 'What is right most often', 'Faint notes too: more to delete, less to add']) : row('Bends', ['Off', 'As pitch bend'], 'bend', ['Each note on its row, nothing between', 'Scoops, slides and vibrato as pitch bend, ±2 semitones'])}
    ${row('Loudness', ['As played', 'All the same'], 'vel', ['Loud notes stay loud and soft notes soft: each MIDI velocity follows the recording', 'Every note equally strong: velocity 96'])}
    <div class="tmnote">${o.hear ? 'Found by listening for every key at once: expect a few wrong notes to fix in the Editor. Outlined notes were heard and are left out.' : 'The notes the Pitch view shows, with its cuts and corrections: fix one there first and it comes out fixed.'}</div>
    <div class="tmgo">${sbt('Cancel', false, 'tmclose')}${sbt('Make the MIDI item', true, 'tmmake')}</div></div>`;
}
const TM_TRACK = { id: 'vnotes', kind: 'midi', input: 'MIDI', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' };
function tmMake() {
  const o = S.tm, src = TM_SRC[o.src], to = 'vnotes', name = `${src.name} notes`, N = tmNotes(o);
  levels.vnotes = levels.vnotes || { l: 0, r: 0, tl: 0 };
  const was = T.findIndex(t => t.id === to); if (was >= 0) T.splice(was, 1);
  const at = T.findIndex(t => t.id === o.src); T.splice(at + 1, 0, { ...TM_TRACK, name, c: src.c, parent: T[at].parent });
  ITEMS[to] = [mk(src.a, src.b, name, 6, { notes: N.map(({ s, d, p, v }) => ({ s, d, p, v })) })];
  S.tm = null; S.sel = new Set([to]); S.pathSel = new Set([to]);
  S.msg = `${N.length} notes from “${src.name}” on a new track under it: choose its instrument in the header — one undo step`;
  return to;
}
MENUS.item.splice(MENUS.item.indexOf('Render items in place') + 1, 0, 'Notes to MIDI…');
MACT['Notes to MIDI…'] = 'tmopen';
Object.assign(ACT2, {
  tmopen: () => { closeFloats(); const src = ITEMS.gl[0].sel ? 'gl' : 'vox'; S.tm = { x: 520, y: 150, src, hear: src === 'gl' ? 1 : 0, keep: 1, vel: 0, bend: 0 }; render(); },
  tmset: v => { const [k, i] = v.split(':'); S.tm[k] = +i; render(); },
  tmclose: () => { S.tm = null; render(); },
  tmmake: () => { tmMake(); render(); },
});
{
  const closeWas = ACT2.owclose;
  ACT2.owclose = v => { if (v === 'tomidi') { S.tm = null; return render(); } closeWas(v); };
  const drawWas = drawWindows;
  drawWindows = () => { drawWas(); if (S.tm) owin('tomidi', 'Notes to MIDI', S.tm, 360, 320, renderToMidi(), 'task'); };
}
const resetExtrasTm = resetExtras;
resetExtras = () => { resetExtrasTm(); S.tm = null; const i = T.findIndex(t => t.id === 'vnotes'); if (i >= 0) T.splice(i, 1); delete ITEMS.vnotes; };

Object.assign(DEMOS, {
  tomidi: () => { calm(); S.playing = false; S.recording = false; desel(); ITEMS.vox[0].sel = true; S.sel = new Set(['vox']); ACT2.tmopen(); S.msg = 'Right click an audio item › Notes to MIDI…: the notes the Pitch view finds, as MIDI'; },
  tomidibends: () => { DEMOS.tomidi(); S.tm.bend = 1; S.msg = 'As pitch bend: the scoops and the vibrato come along, each note still on its row'; },
  tomidichords: () => { calm(); S.playing = false; S.recording = false; desel(); ITEMS.gl[0].sel = true; S.sel = new Set(['gl']); ACT2.tmopen(); S.msg = 'Several at once: the notes of the chords, each on its own row'; },
  tomidifewer: () => { DEMOS.tomidichords(); S.tm.keep = 0; S.msg = 'Fewer: only the notes heard most surely; the rest stay as outlines'; },
  tomidichordsdone: () => { DEMOS.tomidichords(); const to = tmMake(); openEditor(to, 0); },
  tomididone: () => { calm(); S.playing = false; S.recording = false; desel(); S.tm = { src: 'vox', hear: 0, keep: 1, vel: 0, bend: 0 }; const to = tmMake(); openEditor(to, 0); },
});
