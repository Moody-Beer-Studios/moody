// The mock of the window, 21: templates (proposal, #templates). New project asks which template to start from
// (Empty first), then lists its song (tempo, sections: a row apart) and its tracks, all ticked: Space or a click
// ticks, ⌘A all or none of the tracks, typing narrows, Enter starts. Import tracks asks the same from a template
// or a project, none ticked. Save as template asks a name, then what it keeps: the set-up, the song, the items. All in the palette's shape: Moody asks there, it has no dialogs.
'use strict';

// the templates, each a project: its tracks in order, [id, name, kind, colour, parent]
const TPL_BAND = [['click', 'Click', 'click', 0, null], ['drf', 'Drums', 'folder', 4, null], ['kick', 'Kick', 'audio · in 3', 4, 'drf'],
  ['snare', 'Snare', 'audio · in 4', 4, 'drf'], ['oh', 'Overheads', 'audio · in 5–6', 4, 'drf'], ['bass', 'Bass', 'audio · in 2', 1, null],
  ['gtf', 'Guitars', 'folder', 2, null], ['gl', 'Guitar Left', 'Helix Native', 2, 'gtf'], ['gr', 'Guitar Right', 'Helix Native', 3, 'gtf'],
  ['vox', 'Vocal', 'audio · in 1', 0, null], ['rv', 'Reverb', 'bus', 5, null], ['dl', 'Delay', 'bus', 5, null]];
const TPLS = [
  { n: 'Band', note: '10 tracks · 120 bpm · 4 sections', items: false, song: '120 bpm · 4/4 · Intro, Verse, Chorus, Outro', tracks: TPL_BAND },
  { n: 'Vocal demo', note: '5 tracks · 92 bpm · with items', items: true, song: '92 bpm · 4/4 · Verse, Chorus', tracks: [['click', 'Click', 'click', 0, null], ['guide', 'Guide guitar', 'audio · in 1', 2, null],
    ['vox', 'Vocal', 'audio · in 1', 0, null], ['dbl', 'Double', 'audio · in 1', 0, null], ['rv', 'Plate', 'bus', 5, null]] },
  { n: 'Drums only', note: '5 tracks · no song', items: false, song: null, tracks: TPL_BAND.slice(0, 5).concat([['rv', 'Room', 'bus', 5, null]]) },
];
const TPL_RECENT = [['The Great Nothing', '~/Music/Moody/Reaper'], ['affectionate-shannon', '~/Music/Moody/Sketches']];
// what Save as template keeps: the set-up always, the song and the items as ticked
const TPL_KEEP = [['setup', 'Tracks, fx and routing', 'always kept'], ['song', 'The song', '127 bpm · 7/8 · Intro, Riff 1, Fill, Riffage'], ['items', 'Items', '23, with their recordings']];

const tplTracks = () => S.tpl.from.tracks;
const tplKids = id => tplTracks().filter(t => t[4] === id);
// a folder is ticked when every track inside is, half when some are
function tplTick(t) { const k = tplKids(t[0]); if (t[2] !== 'folder' || !k.length) return S.tpl.ticks.has(t[0]) ? 'on' : '';
  const n = k.filter(c => S.tpl.ticks.has(c[0])).length; return n === k.length ? 'on' : n ? 'some' : ''; }
const tplCount = () => tplTracks().filter(t => t[2] !== 'folder' && S.tpl.ticks.has(t[0])).length;
const tplTotal = () => tplTracks().filter(t => t[2] !== 'folder').length;
const tplHasItems = () => S.tpl.why === 'import' && S.tpl.from.items && tplCount() > 0;
function tplRows() {
  const P = S.tpl, q = P.q.trim().toLowerCase();
  if (P.step === 'from') {
    const rows = P.why === 'new' ? [{ n: 'Empty', note: 'a new idea, as now' }] : [];
    TPLS.forEach(t => rows.push({ n: t.n, note: t.note, tpl: t }));
    if (P.why === 'import') { TPL_RECENT.forEach(([n, w]) => rows.push({ n, note: w, tpl: { n, note: w, items: true, song: '96 bpm · 4/4 · 9 sections', tracks: TPL_BAND } })); rows.push({ n: 'Another project…', note: 'the chooser' }); }
    return rows.filter(r => !q || r.n.toLowerCase().includes(q));
  }
  if (P.step === 'keep') return TPL_KEEP.map(([k, n, note]) => ({ keep: k, n, note }));
  if (P.step === 'replace') return [{ n: 'Replace', note: `the template “${P.name}” as it is now` }, { n: 'Back', note: 'choose another name' }];
  if (P.step !== 'tracks') return [];
  const hit = t => !q || t[1].toLowerCase().includes(q) || t[2].toLowerCase().includes(q);
  const rows = tplTracks().filter(t => hit(t) || (t[2] === 'folder' && tplKids(t[0]).some(hit))).map(t => ({ t }));
  if (P.from.song && (!q || 'the song'.includes(q) || P.from.song.toLowerCase().includes(q))) rows.unshift({ song: true });
  if (tplHasItems()) rows.push({ items: true });
  return rows;
}
function tplHead() {
  const P = S.tpl;
  if (P.step === 'from') return P.why === 'new' ? 'Start from' : 'Tracks from';
  if (P.step === 'tracks') return P.why === 'new' ? `Start with · ${P.song ? 'the song, ' : ''}${tplCount()} of ${tplTotal()} tracks` : `Tracks to import · ${tplCount()} of ${tplTotal()}${P.song ? ' and its song' : ''}`;
  if (P.step === 'name') return 'Save as template';
  if (P.step === 'keep') return `What “${P.name}” keeps`;
  return `“${P.name}” is a template already`;
}
function tplList() {
  const P = S.tpl, rows = tplRows(); P.hi = clamp(P.hi, 0, Math.max(0, rows.length - 1)); const from = clamp(P.hi - 11, 0, Math.max(0, rows.length - 12));
  const tick = on => `<span class="tick ${on ? 'on' : ''}">${on ? '✓' : ''}</span>`;
  return rows.slice(from, from + 12).map((r, j) => { const i = j + from, hi = i === P.hi ? 'hi' : '', after = i > 0 && rows[i - 1].song ? 'tsep' : '';
    if (r.song) return `<div class="prow tk ${hi}" data-act="tplrow" data-v="${i}">${tick(P.song)}<span class="t"><b>${P.why === 'new' ? 'The song' : 'Its song, in place of this one’s'}</b></span><span class="via">${esc(P.from.song)}</span></div>`;
    if (r.keep) { const on = r.keep === 'setup' || P.keep[r.keep]; return `<div class="prow tk ${hi} ${r.keep === 'setup' ? 'fixed' : ''}" data-act="tplrow" data-v="${i}">${tick(on)}<span class="t">${esc(r.n)}</span><span class="via">${esc(r.note)}</span></div>`; }
    if (r.items) return `<div class="prow tk tsep ${hi}" data-act="tplrow" data-v="${i}"><span class="tick ${P.items ? 'on' : ''}">${P.items ? '✓' : ''}</span><span class="t">With their items</span><span class="via">${P.from.items ? 'the recordings copied into this project' : 'it has none'}</span></div>`;
    if (r.t) { const t = r.t, k = tplTick(t), deep = t[4] ? 1 : 0;
      return `<div class="prow tk ${hi} ${after}" data-act="tplrow" data-v="${i}"><span class="tick ${k}">${k === 'on' ? '✓' : k === 'some' ? '–' : ''}</span><i class="dot" style="background:var(--t${t[3]});margin-left:${deep * 16}px"></i><span class="t">${t[2] === 'folder' ? '<b>' + esc(t[1]) + '</b>' : esc(t[1])}</span><span class="via">${esc(t[2])}</span></div>`; }
    return `<div class="prow ${hi}" data-act="tplrow" data-v="${i}"><span class="t">${esc(r.n)}</span><span class="via">${esc(r.note)}</span></div>`; }).join('');
}
function tplHint() {
  const P = S.tpl;
  if (P.step === 'tracks') return P.err || 'Space ticks · ⌘A all or none · type to narrow · Enter ' + (P.why === 'new' ? 'starts' : 'imports') + ' · Esc goes back';
  if (P.step === 'name') return P.err || 'Enter goes on · Esc closes';
  if (P.step === 'keep') return 'Space ticks · Enter saves · Esc goes back';
  return 'Enter chooses · Esc ' + (P.step === 'from' ? 'closes' : 'goes back');
}
function drawTpl() {
  win.querySelectorAll('.tplpal, .tplscrim').forEach(el => el.remove()); const P = S.tpl; if (!P) return;
  const sc = document.createElement('div'); sc.className = 'scrim tplscrim'; sc.dataset.act = 'tplclose'; win.appendChild(sc);
  const d = document.createElement('div'); d.className = 'pal tplpal'; d.dataset.zone = 'palette';
  const ask = P.step === 'name' ? `<input id="tplq" placeholder="Name of the template" value="${esc(P.name)}" aria-label="Name of the template" autocomplete="off">`
    : P.step === 'from' || P.step === 'tracks' ? `<input id="tplq" placeholder="type to narrow" value="${esc(P.q)}" aria-label="Narrow the rows" autocomplete="off">` : '';
  d.innerHTML = `<div class="pq"><span class="tplh">${esc(tplHead())}</span>${ask}</div>${P.step === 'name' ? '' : `<div class="plist">${tplList()}</div>`}<div class="phint">${esc(tplHint())}</div>`;
  win.appendChild(d); const inp = d.querySelector('input'); if (!inp) return focusWin();
  const put = () => { if (!inp.isConnected) return; inp.focus({ preventScroll: true }); const n = inp.value.length; inp.setSelectionRange(n, n); }; put(); setTimeout(put, 0); // a state jumped to focuses the window after drawing
}
function tplFill() { const d = win.querySelector('.tplpal'); if (!d) return drawTpl(); const l = d.querySelector('.plist'); if (l) l.innerHTML = tplList(); d.querySelector('.tplh').textContent = tplHead(); d.querySelector('.phint').textContent = tplHint(); }
const tpl0 = why => ({ why, step: why === 'save' ? 'name' : 'from', q: '', hi: 0, from: null, ticks: new Set(), items: false, song: false, keep: { song: true, items: false }, name: '', err: '' });
function tplOpen(why) { S.pal = null; S.about = null; S.settings = null; closeFloats(); hideTip(); S.tpl = tpl0(why); render(); }
function tplClose(msg) { S.tpl = null; if (msg !== undefined) S.msg = msg; render(); focusWin(); }
function tplToggle(r) {
  const P = S.tpl; P.err = '';
  if (r.items) { P.items = !P.items; return; }
  if (r.song) { P.song = !P.song; return; }
  if (r.keep) { if (r.keep === 'setup') { P.err = ''; return; } P.keep[r.keep] = !P.keep[r.keep]; return; }
  const t = r.t, ids = t[2] === 'folder' ? [t[0], ...tplKids(t[0]).map(c => c[0])] : [t[0]], on = tplTick(t) !== 'on';
  ids.forEach(id => on ? P.ticks.add(id) : P.ticks.delete(id));
  if (t[4]) { const f = tplTracks().find(x => x[0] === t[4]); if (tplTick(f) === 'on') P.ticks.add(f[0]); else P.ticks.delete(f[0]); }
}
function tplEnter() {
  const P = S.tpl, rows = tplRows(), r = rows[P.hi];
  if (P.step === 'from') { if (!r) return;
    if (r.n === 'Empty') return tplClose('A new idea: it is kept among the ideas once there is something in it');
    if (!r.tpl) return tplClose('Opens the system’s chooser for a project, then lists its tracks');
    P.from = r.tpl; P.step = 'tracks'; P.q = ''; P.hi = 0; P.items = P.why === 'import' && !TPLS.includes(r.tpl); P.song = P.why === 'new' && !!r.tpl.song;
    P.ticks = new Set(P.why === 'new' ? r.tpl.tracks.map(t => t[0]) : []); return drawTpl(); }
  if (P.step === 'tracks') { const n = tplCount(); if (!n && !(P.why === 'import' && P.song)) { P.err = 'Tick a track first: Space ticks the lit row'; return tplFill(); }
    const out = tplTracks().filter(t => t[2] !== 'folder' && !P.ticks.has(t[0])).map(t => t[1]), from = P.from.n;
    if (P.why === 'new') return tplClose(`A new idea from “${from}”: ${n} of ${tplTotal()} tracks${out.length ? ' (without ' + out.slice(0, 3).join(', ') + (out.length > 3 ? '…' : '') + ')' : ''}, ${P.song ? 'its song' : 'no song: 120 bpm, 4/4, no sections'}`);
    if (!n) return tplClose(`The song of “${from}” in place of this one’s: ${from === 'Band' ? '120 bpm, 4 sections' : 'its tempo and sections'}. One undo step`);
    const sends = P.ticks.has('rv') || !P.ticks.has('vox') ? '' : `; the Vocal's send to “Reverb” was left out: no track of that name here`;
    return tplClose(`Imported ${n} track${n > 1 ? 's' : ''} from “${from}”${P.items ? ' with their items' : ''}${P.song ? ' and its song' : ''}, after the selected track: one undo step${sends}`); }
  if (P.step === 'name') { const nm = P.name.trim(); if (!nm) { P.err = 'Give it a name'; return drawTpl(); }
    P.name = nm; P.step = TPLS.some(t => t.n.toLowerCase() === nm.toLowerCase()) ? 'replace' : 'keep'; P.hi = 0; return drawTpl(); }
  if (P.step === 'replace') { if (P.hi === 1) { P.step = 'name'; return drawTpl(); } P.step = 'keep'; P.hi = 0; return drawTpl(); }
  if (P.step === 'keep') return tplClose(`Saved as the template “${P.name}”: ${T.length} tracks, ${P.keep.song ? 'the song' : 'no song'}, ${P.keep.items ? 'its items' : 'no items'}. The project open stays as it was`);
}
// the questions take every key while they are open
win.addEventListener('keydown', e => {
  const P = S.tpl; if (!P) return; e.stopImmediatePropagation();
  const rows = tplRows();
  if (e.key === 'Escape') { e.preventDefault(); if (P.step === 'tracks') { P.step = 'from'; P.q = ''; P.hi = 0; P.err = ''; return drawTpl(); }
    if (P.step === 'keep' || P.step === 'replace') { P.step = 'name'; return drawTpl(); } return tplClose(); }
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); P.hi = clamp(P.hi + (e.key === 'ArrowDown' ? 1 : -1), 0, rows.length - 1); return tplFill(); }
  if (e.key === 'Enter') { e.preventDefault(); return tplEnter(); }
  if ((P.step === 'tracks' || P.step === 'keep') && e.key === ' ') { e.preventDefault(); const r = rows[P.hi]; if (r) { tplToggle(r); tplFill(); } return; }
  if (P.step === 'tracks' && e.metaKey && e.key.toLowerCase() === 'a') { e.preventDefault(); const all = tplCount() === tplTotal();
    P.ticks = new Set(all ? [] : tplTracks().map(t => t[0])); P.err = ''; return tplFill(); }
}, true);
win.addEventListener('input', e => { const P = S.tpl; if (!P || e.target.id !== 'tplq') return; if (P.step === 'name') { P.name = e.target.value; P.err = ''; return; } P.q = e.target.value; P.hi = 0; tplFill(); });
Object.assign(ACT2, {
  tplrow: v => { const P = S.tpl; if (!P) return; P.hi = +v; const r = tplRows()[P.hi]; if (!r) return;
    if (P.step === 'tracks' || P.step === 'keep') { tplToggle(r); tplFill(); return win.querySelector('#tplq')?.focus({ preventScroll: true }); } tplEnter(); },
  tplclose: () => tplClose(),
});
const resetExtrasTpl = resetExtras;
resetExtras = () => { resetExtrasTpl(); S.tpl = null; };
const drawOverlaysTpl = drawOverlays;
drawOverlays = () => { drawOverlaysTpl(); drawTpl(); };
CMDS.push(
  { n: 'New project', id: 'project.new', k: '⌘N', alias: 'template, new song, start, empty', f: () => tplOpen('new') },
  { n: 'Save as template…', id: 'project.save_template', k: '', alias: 'template, set-up, start songs from', f: () => tplOpen('save') },
  { n: 'Import tracks…', id: 'track.import', k: '', alias: 'template, tracks from a project, bring tracks', f: () => tplOpen('import') },
  { n: 'Open a template…', id: 'project.open_template', k: '', alias: 'edit template, change template', choose: () => TPLS.map(t => [t.n, t.note]) },
  { n: 'Remove a template…', id: 'project.remove_template', k: '', alias: 'delete template', choose: () => TPLS.map(t => [t.n, 'its folder goes to the Trash']) },
);
Object.assign(DEMOS, {
  tplnew: () => { calm(); S.tpl = tpl0('new'); S.tpl.hi = 1; S.msg = '⌘N with templates: Empty first, then the templates; Enter goes on to the tracks'; },
  tplimport: () => { calm(); S.tpl = tpl0('import'); const P = S.tpl; P.from = TPLS[0]; P.step = 'tracks'; P.ticks = new Set(['vox', 'rv']); P.hi = 10; S.msg = 'Import tracks: none ticked to start; Space ticks the lit row'; },
  tplsave: () => { calm(); S.tpl = tpl0('save'); S.tpl.name = 'Band rehearsal'; S.msg = 'Save as template: a name, then what it keeps: the set-up, the song, the items'; },
});
