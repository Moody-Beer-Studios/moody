// The mock of the window, 50: linked copies of items (proposal, #linked). Items with the same link hold one music:
// here the very same list of notes, so a change to one shows in all. A linked item has a chain at the right of its
// name strip; with one selected the others are outlined with dashes. Duplicate linked (⌃D) makes them, the Editor's
// line says how many a change reaches, and Make independent lets one go.
'use strict';

IC.link = '<path d="M6.8 9.2l2.4-2.4"/><path d="M7.4 5l1.5-1.5a2.55 2.55 0 013.6 3.6L11 8.6"/><path d="M8.6 11l-1.5 1.5a2.55 2.55 0 01-3.6-3.6L5 7.4"/>';
const LK = { seq: 1, notes: {}, saved: null };
const lkOf = it => it && it.link ? allItems().filter(i => i.link === it.link) : [];
const lkOwner = it => Object.keys(ITEMS).find(k => ITEMS[k].includes(it));
const lkMidi = it => { const t = byId(lkOwner(it)); return !!t && t.kind === 'midi'; };
// One list of notes for all: whoever swapped theirs for another list gives it to the rest. A lone link is none.
function lkSync() {
  const by = {}; allItems().forEach(i => { if (i.link) (by[i.link] = by[i.link] || []).push(i); });
  Object.entries(by).forEach(([k, its]) => { if (its.length < 2) return its.forEach(i => delete i.link);
    if (!lkMidi(its[0])) { const h = LK.notes[k], c = its.find(i => h != null && !!i.rev !== h) || its[0]; LK.notes[k] = !!c.rev; return its.forEach(i => { i.rev = c.rev; }); }
    const had = LK.notes[k], changed = its.find(i => i.notes && had && i.notes !== had) || its.find(i => i.notes) || its[0];
    LK.notes[k] = notesOf(lkOwner(changed), changed); its.forEach(i => { i.notes = LK.notes[k]; }); });
}
const drawLanesBeforeLinks = drawLanes;
drawLanes = () => { lkSync(); drawLanesBeforeLinks(); }; // eslint-disable-line no-func-assign
const drawItemBeforeLinks = drawItem;
drawItem = (x, C, it, a, b, y0, h, c, o = {}) => { // eslint-disable-line no-func-assign
  drawItemBeforeLinks(x, C, it, a, b, y0, h, c, o); if (!it.link || o.lane) return;
  const X0 = C.bx(a), X1 = C.bx(b) - 1, T0 = y0 + 2, B0 = y0 + h - 3; if (X1 < 0 || X0 > C.W) return;
  if (h >= 40 && X1 - X0 > 26) { x.save(); x.translate(X1 - 15, T0 + .5); x.scale(.75, .75); x.strokeStyle = C.text; x.lineWidth = 1.7; x.lineCap = 'round'; x.stroke(new Path2D('M6.8 9.2l2.4-2.4M7.4 5l1.5-1.5a2.55 2.55 0 013.6 3.6L11 8.6M8.6 11l-1.5 1.5a2.55 2.55 0 01-3.6-3.6L5 7.4')); x.restore(); }
  if (!it.sel && lkOf(it).some(i => i.sel)) { x.save(); x.strokeStyle = C.acc; x.lineWidth = 1.5; x.setLineDash([4, 3]); x.beginPath(); x.roundRect(X0 + .75, T0 + .75, X1 - X0 - 1.5, B0 - T0 - 1.5, 3); x.stroke(); x.restore(); }
};
const lkWords = n => `${n} linked item${n === 1 ? '' : 's'}`;
Object.assign(ACT2, {
  lkdup: () => { const its = allItems().filter(i => i.sel && lkOwner(i)); closeFloats(); if (!its.length) return setMsg('Duplicate linked: select an item first');
    const from = Math.min(...its.map(i => i.a)), to = Math.max(...its.map(i => i.b)); desel();
    its.forEach(it => { const tid = lkOwner(it); it.link = it.link || 'l' + LK.seq++; if (lkMidi(it)) notesOf(tid, it); ITEMS[tid].push({ ...it, a: it.a + to - from, b: it.b + to - from, sel: true }); ITEMS[tid].sort((p, q) => p.a - q.a); });
    setMsg(`Duplicated ${its.length} item${its.length > 1 ? 's' : ''}, linked: a change inside one is a change in all`); render(); },
  lksel: () => { const it = allItems().find(i => i.sel && i.link), all = lkOf(it); closeFloats(); all.forEach(i => { i.sel = true; }); setMsg(`Selected ${lkWords(all.length)}`); drawLanes(); },
  lkoff: () => { const its = allItems().filter(i => i.sel && i.link), one = its[0], n = lkOf(one).length; closeFloats(); if (!one) return setMsg('Make independent: select a linked item first');
    its.forEach(it => { delete it.link; if (it.notes) it.notes = it.notes.map(q => ({ ...q })); }); S.msg = `Independent now: a change here stays here${n - its.length > 1 ? `, the other ${n - its.length} are still linked` : ''}`; render(); },
  lked: (v, t, el) => { const it = edItem(); closeFloats(); if (!it) return; desel(); it.sel = true; const wr = win.getBoundingClientRect(), r = el.getBoundingClientRect(); drawLanes();
    menu(r.left - wr.left, r.top - wr.top - 88, [{ h: lkWords(lkOf(it).length) }, { n: 'Select the linked items', act: 'lksel' }, { n: 'Make this one independent', act: 'lkoff' }]); },
});
// The lines in an item's menu, and beside the lines that paste and duplicate time
const ctxMenuBeforeLinks = ctxMenu;
ctxMenu = (...a) => { // eslint-disable-line no-func-assign
  const plain = menu; menu = (x, y, items) => { // eslint-disable-line no-func-assign
    const at = n => items.findIndex(i => i.n === n), it = allItems().find(i => i.sel && i.link), d = at('Duplicate items');
    if (d >= 0 && S.linkable) items.splice(d + 1, 0, { n: 'Duplicate linked', k: '⌃D', act: 'lkdup' }, ...(it ? [{ n: `Select the ${lkOf(it).length} linked items`, act: 'lksel' }, { n: 'Make independent', act: 'lkoff' }] : []));
    ['Paste time', 'Duplicate time'].forEach(n => { const i = at(n); if (i >= 0 && S.linkable) items.splice(i + 1, 0, { n: `${n} linked`, act: 'toast', v: `${n} linked` }); });
    plain(x, y, items); };
  try { return ctxMenuBeforeLinks(...a); } finally { menu = plain; } // eslint-disable-line no-func-assign
};
// The Editor's line says how many items a change reaches
const renderEditorBeforeLinks = renderEditor;
renderEditor = () => { const it = !S.edClick && !S.edWhy && !S.ed.au && edItem(), html = renderEditorBeforeLinks(); // eslint-disable-line no-func-assign
  return it && it.link ? html.replace('<span style="flex:1"></span>', `${sbt(`${ic('link', 's12')}Changes ${lkOf(it).length} items ▾`, true, 'lked', '', tip('These notes are shared: what you change here changes in every linked item', '', 'item.make_independent'))}<span style="flex:1"></span>`) : html; };
win.addEventListener('keydown', e => { if (S.linkable && e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'd') { e.preventDefault(); e.stopImmediatePropagation(); ACT2.lkdup(); } }, true);

// ---------- the states ----------
const LKBEAT = beats => { const N = []; for (let s = 0; s < beats; s += .5) { N.push({ s, d: .25, p: 42, v: s % 1 ? 60 : 92 }); if (s % 4 === 0 || s % 4 === 2.5) N.push({ s, d: .25, p: 36, v: 112 }); if (s % 4 === 1 || s % 4 === 3) N.push({ s, d: .25, p: 38, v: 104 }); } return N; };
const resetExtrasLinks = resetExtras;
resetExtras = () => { resetExtrasLinks(); S.linkable = false; LK.notes = {}; if (LK.saved) { Object.keys(LK.saved).forEach(k => { ITEMS[k] = LK.saved[k]; }); LK.saved = null; } }; // eslint-disable-line no-func-assign
function lkSong() { // a beat of four bars, three times, and the vocal's phrase twice
  calm(); LK.saved = { drums: ITEMS.drums, vox: ITEMS.vox }; S.linkable = true; S.lower = false; S.viewStart = 0; S.pos = 2; S.playing = false; S.range = null; S.loop = false; desel();
  const beat = LKBEAT(16), d = (a, o) => mk(a, a + 4, 'Verse beat', 20, { notes: beat, link: 'beat', ...o });
  ITEMS.drums = [d(2), mk(6, 10, 'Chorus beat', 23), d(10), mk(14, 18, 'Chorus beat', 23), d(18)];
  ITEMS.vox = [mk(6, 10, 'Chorus line', 6, { gate: true, fi: .25, fo: .5, link: 'line' }), mk(14, 18, 'Chorus line', 6, { gate: true, fi: .25, fo: 1.2, link: 'line' })];
}
function lkMenu(it, at) { setTimeout(() => { const c = win.querySelector('#lanes'); if (!c) return; const r = c.getBoundingClientRect(), row = (S._rows || []).find(q => q.kind === 'track' && ITEMS[q.t.id] && ITEMS[q.t.id].includes(it)); if (!row) return;
  c.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + (at - S.viewStart) * PXB, clientY: r.top + row.y + 28 })); }, 0); }
Object.assign(DEMOS, {
  linked: () => { lkSong(); ITEMS.drums[2].sel = true; S.sel = new Set(['drums']); S.msg = 'Verse beat · linked with 2 others, outlined'; },
  linkedmenu: () => { lkSong(); ITEMS.drums[2].sel = true; S.sel = new Set(['drums']); lkMenu(ITEMS.drums[2], 13); S.msg = 'Duplicate items makes an ordinary copy, Duplicate linked one that stays the same'; },
  linkededit: () => { lkSong(); const it = ITEMS.drums[2]; it.sel = true; S.sel = new Set(['drums']); byId('drums').drum = true; it.notes.push(...[0, 1, 2, 3].map(k => ({ s: 14 + k * .5, d: .25, p: [50, 47, 47, 45][k], v: 96 + k * 6, sel: true }))); S.ed.tid = 'drums'; S.ed.i = 2; S.edWhy = null; S.lower = true; S.panel = 'editor'; S.focus = 'editor'; S.msg = 'Added 4 notes, in 3 linked items'; },
  linkedfill: () => { lkSong(); const it = ITEMS.drums[4]; delete it.link; it.notes = it.notes.filter(n => n.s < 12).concat(Array.from({ length: 12 }, (_, k) => ({ s: 12 + k / 3, d: .2, p: [38, 50, 47, 45][Math.floor(k / 3)], v: 84 + k * 3 }))); it.sel = true; S.sel = new Set(['drums']); S.msg = 'Independent now: a change here stays here, the other 2 are still linked'; },
});
