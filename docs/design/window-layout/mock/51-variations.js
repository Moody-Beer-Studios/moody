// The mock of the window, 51: a section that plays differently once (proposal, #variations). A variation is a section
// of its own, laid after the end of the song, made of linked copies (50) of what the section holds; the arrangement's
// entry plays it in the section's place. What is linked stays the same in both; what is made independent, added or
// lengthened there is only there. Going back gives the entry its section again and takes the variation away.
'use strict';

IC.vary = '<path d="M2 8h4"/><path d="M6 8c2.5 0 2.5-4 5-4h3M6 8c2.5 0 2.5 4 5 4h3"/><circle class="f" cx="13.5" cy="12" r="1.6"/>';
IC.back = '<path d="M5.5 3.5L3 6l2.5 2.5"/><path d="M3 6h6.5a3.5 3.5 0 010 7H6"/>';
document.head.insertAdjacentHTML('beforeend', `<style>
.aent.varied { background: transparent; box-shadow: inset 2px 0 0 var(--sc); outline: 1px dashed color-mix(in srgb, var(--sc) 80%, transparent); outline-offset: -1px; }
.aent.varied.lit { background: color-mix(in srgb, var(--sc) 50%, transparent); }
.aent .vtag { font-size: 10px; color: var(--accent); flex: none; }
</style>`);
const VR = { gap: 1, saved: null };
const songEnd = () => Math.max(...SECTIONS.filter(s => !s.of).map(s => s.b));
const varyTracks = ['gl', 'drums', 'bass', 'vox'];
// The section's items again, linked, after the song; the entry (or the last time round of it) plays them
function varyMake(i) {
  const A = curArr(), en = A.entries[i], s = secById(en.s), at = Math.max(...SECTIONS.map(q => q.b)) + VR.gap, id = 'v' + Date.now() + i;
  varyTracks.forEach(tid => { const add = []; ITEMS[tid].forEach(it => { const a = Math.max(it.a, s.a), b = Math.min(it.b, s.b); if (b - a < .6) return; if (lkMidi(it)) notesOf(tid, it); it.link = it.link || 'l' + LK.seq++; add.push({ ...it, a: at + a - s.a, b: at + b - s.a, off: (it.off || 0) + a - it.a, fi: a > it.a ? 0 : it.fi, sel: false }); }); ITEMS[tid] = [...ITEMS[tid], ...add]; });
  SECTIONS.push({ id, a: at, b: at + s.b - s.a, n: s.n, c: s.c, of: s.id });
  if (en.n > 1) { en.n--; A.entries.splice(i + 1, 0, { s: id, n: 1 }); } else en.s = id;
  return SECTIONS[SECTIONS.length - 1];
}
function varyBack(i) {
  const A = curArr(), en = A.entries[i], v = secById(en.s); if (!v || !v.of) return; en.s = v.of;
  if (!ARRS.some(q => q.entries.some(e => e.s === v.id))) { SECTIONS.splice(SECTIONS.indexOf(v), 1); varyTracks.forEach(tid => { ITEMS[tid] = ITEMS[tid].filter(it => it.a < v.a - 1e-6 || it.a >= v.b); }); }
  const prev = A.entries[i - 1]; if (prev && prev.s === en.s) { prev.n += en.n; A.entries.splice(i, 1); }
}
Object.assign(ACT2, {
  varymake: v => { closeFloats(); const v0 = varyMake(+v); S.viewStart = Math.max(0, v0.a - 12); S.pos = v0.a; desel(); S.msg = `“${v0.n}” has a variation after the end of the song: change it there`; render(); },
  varyback: v => { closeFloats(); const n = secById(curArr().entries[+v].s).n; varyBack(+v); S.msg = `Plays “${n}” again as the others do; the variation is gone (⌘Z brings it back)`; render(); },
});
// The arrangement's list: a varied entry is dashed and says so, with a button back; a plain one has a button to vary it
const renderArrBeforeVary = renderArr;
renderArr = () => { let html = renderArrBeforeVary(); const A = curArr(); if (!A || !S.varying) return html; // eslint-disable-line no-func-assign
  const d = document.createElement('div'); d.innerHTML = html;
  d.querySelectorAll('.aent[data-ent]').forEach(el => { const i = +el.dataset.ent, s = secById(A.entries[i].s), len = el.querySelector('.len');
    if (s.of) { el.classList.add('varied'); len.insertAdjacentHTML('beforebegin', `<span class="vtag">variation</span>`); }
    len.insertAdjacentHTML('afterend', s.of ? `<button class="sq" data-act="varyback" data-v="${i}" ${tip('Back to the section as the others play it', '', 'arrangement.revert_variation')}>${ic('back', 's12')}</button>` : `<button class="sq" data-act="varymake" data-v="${i}" ${tip(A.entries[i].n > 1 ? 'Make the last time different' : 'Make this one different', '', 'arrangement.make_variation')}>${ic('vary', 's12')}</button>`); });
  d.querySelectorAll('.aent[data-sec]').forEach(el => { const s = secById(el.dataset.sec); if (s && s.of) { el.classList.add('varied'); el.querySelector('.len').insertAdjacentHTML('beforebegin', '<span class="vtag">variation</span>'); } });
  return d.innerHTML; };
// On the timeline: where the song ends, and the variations after it, dashed in the Sections lane
const drawGlobalsBeforeVary = drawGlobals;
drawGlobals = (g, C, dpr) => { drawGlobalsBeforeVary(g, C, dpr); if (!S.varying || !S.glanes.sections || !SECTIONS.some(s => s.of)) return; // eslint-disable-line no-func-assign
  const y = g.getContext('2d'), bx = C.bx, end = bx(songEnd());
  SECTIONS.filter(s => s.of).forEach(s => { const X = bx(s.a) + 1.5, w = bx(s.b) - bx(s.a) - 3; y.fillStyle = C.panel; y.fillRect(X - .5, 25, w + 1, 15); y.fillStyle = col(`--t${s.c}`); y.globalAlpha = .16; y.fillRect(X, 25, w, 15); y.globalAlpha = 1; y.strokeStyle = col(`--t${s.c}`); y.lineWidth = 1; y.setLineDash([4, 3]); y.strokeRect(X, 25.5, w, 14); y.setLineDash([]);
    const A = curArr(), p = A ? A.entries.findIndex(e => e.s === s.id) + 1 : 0; y.fillStyle = C.text; y.font = '500 10.5px Inter, sans-serif'; y.fillText(s.n, X + 6, 36); const nw = y.measureText(s.n).width; y.fillStyle = C.acc; y.font = '500 10px Inter, sans-serif'; y.fillText('variation', X + 12 + nw, 36); if (p) { const vw = y.measureText('variation').width; y.fillStyle = C.dim; y.font = '500 10px "JetBrains Mono", monospace'; y.fillText(String(p), X + 20 + nw + vw, 36); } });
  y.fillStyle = C.text; y.globalAlpha = .8; y.fillRect(Math.round(end), 22, 2, 20); y.globalAlpha = 1; };
const cmLanesDrawBeforeVary = cmLanesDraw;
cmLanesDraw = (x, C, total) => { cmLanesDrawBeforeVary(x, C, total); if (!S.varying || !SECTIONS.some(s => s.of)) return; const e = Math.round(C.bx(songEnd())); // eslint-disable-line no-func-assign
  x.fillStyle = C.text; x.globalAlpha = .55; x.fillRect(e, 0, 2, total); x.globalAlpha = 1; };
const resetExtrasVary = resetExtras;
resetExtras = () => { resetExtrasVary(); S.varying = false; if (VR.saved) { const v = VR.saved; VR.saved = null; varyTracks.forEach(k => { ITEMS[k] = v.items[k]; }); allItems().forEach(i => { delete i.link; }); SECTIONS.splice(0, SECTIONS.length, ...v.sections); ARRS.splice(0, ARRS.length, ...v.arrs); COMP.gr = v.comp; LANES.gr[0].items = v.lane; } }; // eslint-disable-line no-func-assign
function varySong() {
  calm(); VR.saved = { items: Object.fromEntries(varyTracks.map(k => [k, [...ITEMS[k]]])), sections: [...SECTIONS], arrs: ARRS.map(a => ({ ...a, entries: a.entries.map(e => ({ ...e })) })), comp: COMP.gr.map(p => [...p]), lane: [...LANES.gr[0].items] };
  S.varying = true; S.linkable = true; S.lower = false; S.task.arrangement = TASK0('arrangement'); S.arr = 'live'; S.loop = false; S.playing = false; S.range = null; desel(); S.glanes.sections = true;
}
function variedSong() { // the last Riffage, varied: a harmony, a fill in the drums, two bars more
  varySong(); ITEMS.vox = [ITEMS.vox[0]]; const v = varyMake(2), at = v.a; S.viewStart = 17; S.pos = at;
  LANES.gr[0].items = [...LANES.gr[0].items, mk(at, at + 10, '', 5)]; COMP.gr = [...COMP.gr, [at, at + 10, 0]];
  const ds = ITEMS.drums.filter(i => i.a >= at), last = ds[ds.length - 1]; delete last.link; last.label = 'Fill'; last.b += 2; last.notes = Array.from({ length: 24 }, (_, k) => ({ s: k * .667, d: .2, p: [38, 50, 47, 45][Math.floor(k / 3) % 4], v: 80 + k * 1.6 }));
  ITEMS.vox.push(mk(at + 2, at + 9, 'Harmony', 9, { fi: .3, fo: 1.5, gate: true })); v.b += 2;
}
Object.assign(DEMOS, {
  vary: () => { variedSong(); S.msg = 'The last Riffage is a variation: a harmony, a fill and two bars more. What has a chain is still shared'; },
  varybefore: () => { varySong(); S.viewStart = 0; S.pos = 18; S.msg = 'Riffage plays twice. The fork makes its last time different'; },
  varyplay: () => { variedSong(); const v = SECTIONS.find(s => s.of); S.pos = v.a + 3; S.playFrom = v.a; S.arrAt = arrFlat(curArr()).findIndex(f => f.s === v); S.playing = true; S.msg = ''; },
});
