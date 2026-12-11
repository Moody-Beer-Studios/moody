// The mock of the window, 26: versions of the project (proposal, #versions). The History window gets a second
// view, Versions: the versions as a tree, newest at the top, each said in words by what it changed; one picked
// says what differs from now, and can be gone to (one undo step), opened as a copy or have tracks taken from it.
// ⌥⌘S makes a version, named as it is made. A version made while back on an older one starts a branch.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.hview { flex: none; display: flex; gap: 2px; padding: 6px 8px 4px; border-bottom: 1px solid var(--line); }
.hview .sbt { flex: 1; height: 20px; font-size: 10.5px; }
.vlist { flex: 1; min-height: 0; overflow-y: auto; position: relative; padding: 4px 6px; scrollbar-width: thin; }
.vgraph { position: absolute; left: 6px; top: 4px; pointer-events: none; }
.vrow { position: relative; height: 34px; display: grid; grid-template-columns: 40px minmax(0, 1fr) auto; gap: 6px; align-items: center; padding: 0 6px 0 0; border-radius: 3px; cursor: pointer; }
.vrow:hover { background: var(--btn); }
.vrow.sel { background: var(--btn); box-shadow: inset 2px 0 0 var(--accent); }
.vrow .vt { display: grid; min-width: 0; line-height: 1.25; }
.vrow .vt b, .vrow .vt i { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.vrow .vt b { font-size: 11px; font-weight: 500; }
.vrow .vt i { font-size: 10px; color: var(--faint); font-style: normal; }
.vrow.now .vt b { font-weight: 600; }
.vrow .vw { font: 10px var(--f-mono); color: var(--faint); display: flex; gap: 6px; align-items: center; }
.vrow .vw .sbt { font: 10.5px var(--f-ui); height: 20px; padding: 0 8px; }
.vrow .vstar { cursor: pointer; color: var(--faint); font-size: 12px; width: 12px; text-align: center; }
.vrow .vstar.on { color: var(--accent); }
.vrow input.vname { font: 500 11px var(--f-ui); color: var(--text); background: var(--groove); border: 1px solid var(--accent); border-radius: 3px; padding: 2px 5px; outline: none; min-width: 0; }
.vpick { flex: none; border-top: 1px solid var(--line); padding: 8px 12px 10px; display: grid; gap: 6px; font-size: 11px; }
.vpick h6 { margin: 0; font: 600 11.5px var(--f-ui); display: flex; gap: 8px; align-items: baseline; }
.vpick h6 span { font: 10px var(--f-mono); color: var(--faint); font-weight: 400; }
.vpick ul { margin: 0; padding: 0 0 0 14px; color: var(--dim); display: grid; gap: 1px; }
.vpick .vb { display: flex; gap: 4px; flex-wrap: wrap; }
.vpick .vb .sbt { height: 20px; font-size: 10.5px; padding: 0 8px; }
.vpick .vnote { color: var(--faint); font-size: 10.5px; }
</style>`);

// The versions as the core keeps them: a parent each, the column of the tree it is drawn in, and what it changed
// against its parent, in words (worked out as Alone works out a step's changes: field by field).
const V0 = () => [
  { id: 1, t: '28 Nov 21:10', d: 'First version: 4 tracks', parent: null, col: 0 },
  { id: 2, t: '30 Nov 20:02', name: 'Demo for the band', star: true, d: 'Added Vocal · Tempo 116 → 120', parent: 1, col: 0 },
  { id: 3, t: '2 Dec 22:40', d: 'Guitar Right played again · 12 items moved', parent: 2, col: 0, auto: 'when it was opened' },
  { id: 4, t: '4 Dec 19:30', name: 'Acoustic try', d: 'Guitars muted · Added Acoustic', parent: 2, col: 1 },
  { id: 5, t: '5 Dec 21:15', name: 'Slower bridge', d: 'Bridge at 112 bpm · Bass riff rewritten', parent: 3, col: 0 },
  { id: 6, t: '9 Dec 22:05', d: 'Saturator on Bass · Vocal take 3 comped', parent: 5, col: 0, auto: 'when it was closed' },
];
// what differs between a version and the project now, as the picked version's pane lists it
const VDIFF = {
  1: ['No Vocal, no Bass riff', 'Tempo 116', 'Guitar Right: the first take', 'No Saturator on Bass'],
  2: ['Tempo 120 everywhere: no slower Bridge', 'Bass riff as first played', 'Guitar Right: the first take', 'No Saturator on Bass'],
  3: ['Tempo 120 everywhere: no slower Bridge', 'Bass riff as first played', 'No Saturator on Bass'],
  4: ['Guitars muted, an Acoustic track', 'Tempo 120 everywhere', 'No Bass riff rewrite, no Saturator', 'Vocal take 3 not comped'],
  5: ['No Saturator on Bass', 'Vocal take 3 not comped'],
  6: ['Pan of Guitar Left, L40 → L100', 'Vocal: 2 items moved', 'Sections renamed: Riff 1 → Verse', '4 more changes'],
};
S.vers = null;
const vReset = () => { S.vers = { L: V0(), at: 6, sel: 6, changed: 7, naming: null, view: 'steps' }; };
vReset();
const vById = id => S.vers.L.find(v => v.id === id);
const vTitle = v => v.name || v.d;
// the column a new child of `p` goes in: its parent's, unless that parent has a child already (then it branches)
const vColFor = p => S.vers.L.some(v => v.parent === p) ? Math.max(...S.vers.L.map(v => v.col)) + 1 : (vById(p) || { col: 0 }).col;
const vClock = () => `11 Dec ${19 + Math.floor(S.vers.L.length / 6)}:${String(10 + S.vers.L.length * 3).padStart(2, '0')}`;

function renderVersions() {
  const V = S.vers, rows = [...V.L].sort((a, b) => b.id - a.id), RH = 34, cx = c => 12 + c * 13;
  const now = V.changed > 0, off = now ? 1 : 0, yOf = id => (rows.findIndex(v => v.id === id) + off) * RH + RH / 2;
  const n = rows.length + off, cols = Math.max(...V.L.map(v => v.col)) + 1;
  // the tree: a line from each version down to its parent, a bend where it branched off
  const lines = rows.filter(v => v.parent != null).map(v => {
    const p = vById(v.parent); if (!p) return ''; const x1 = cx(v.col), y1 = yOf(v.id), x2 = cx(p.col), y2 = yOf(p.id);
    const d = x1 === x2 ? `M${x1} ${y1}V${y2}` : `M${x1} ${y1}V${y2 - 12}Q${x1} ${y2 - 2} ${x2 + (x1 > x2 ? 5 : -5)} ${y2 - 2}`;
    return `<path d="${d}" fill="none" stroke="var(--t${(v.col + 1) % 6})" stroke-width="1.6" opacity=".8"/>`;
  }).join('');
  const atV = vById(V.at), nowLine = now ? `<path d="M${cx(atV.col)} ${RH / 2}V${yOf(V.at)}" stroke="var(--faint)" stroke-width="1.4" stroke-dasharray="2 3" fill="none"/><circle cx="${cx(atV.col)}" cy="${RH / 2}" r="4.5" fill="var(--panel)" stroke="var(--accent)" stroke-width="1.6"/>` : '';
  const dots = rows.map(v => { const here = v.id === V.at; return `<circle cx="${cx(v.col)}" cy="${yOf(v.id)}" r="${here ? 5 : 3.6}" fill="${here ? 'var(--accent)' : `var(--t${(v.col + 1) % 6})`}" stroke="var(--panel)" stroke-width="1.5"/>`; }).join('');
  const graph = `<svg class="vgraph" width="${12 + cols * 13}" height="${n * RH}">${lines}${nowLine}${dots}</svg>`;
  const nowRow = now ? `<div class="vrow now ${V.sel === 'now' ? 'sel' : ''}" data-act="vsel" data-v="now" ${tip('The project as it is: what a new version would keep')}><span></span><span class="vt"><b>Now</b><i>${V.changed} change${V.changed > 1 ? 's' : ''} since “${esc(vTitle(atV))}”</i></span><span class="vw">${sbt('New version', false, 'vsave', '', tip('Keep the project as it is now as a version', '⌥⌘S', 'project.new_version'))}</span></div>` : '';
  const list = rows.map(v => {
    const named = V.naming === v.id;
    const t = named ? `<input class="vname" value="${esc(v.name || '')}" placeholder="${esc(v.d)}" ${tip('Name it, or leave it to be said by what it changed — Enter keeps it')}>` : `<b>${esc(vTitle(v))}</b>`;
    const sub = v.name ? v.d : v.auto ? `made ${v.auto}` : '';
    return `<div class="vrow ${V.sel === v.id ? 'sel' : ''}" data-act="vsel" data-v="${v.id}" ${tip(v.id === V.at ? 'The version the project was last at' : 'Pick it to see what differs from now')}><span></span><span class="vt">${t}${sub ? `<i>${esc(sub)}</i>` : ''}</span><span class="vw">${v.t}<span class="vstar ${v.star ? 'on' : ''}" data-act="vstar" data-v="${v.id}" ${tip(v.star ? 'Starred: never thinned out' : 'Star it: never thinned out')}>${v.star ? '★' : '☆'}</span></span></div>`;
  }).join('');
  const pick = V.sel === 'now' ? `<div class="vpick"><h6>Now</h6><div class="vnote">The project as it is, saved as you go. ⌥⌘S keeps it as a version; what you change after goes on from there.</div></div>` : (() => {
    const v = vById(V.sel); if (!v) return '';
    const here = v.id === V.at && !now;
    return `<div class="vpick"><h6>${esc(vTitle(v))}<span>${v.t}</span></h6>${here ? '<div class="vnote">The project is at this version: nothing differs.</div>' : `<div class="vnote">Differs from now:</div><ul>${(VDIFF[v.id] || ['Only what was made after it']).map(x => `<li>${esc(x)}</li>`).join('')}</ul>`}
      <div class="vb">${here ? '' : sbt('Go to it', true, 'vgo', v.id, tip('The project becomes this version, as one undo step; what you have now is kept as a version first'))}${sbt('Open as a copy…', false, 'vcopy', v.id, tip('This version as a project of its own, beside this one; the audio is shared, not copied'))}${here ? '' : sbt('Take tracks…', false, 'vtake', v.id, tip('Bring tracks back from this version into the project now, as Import tracks does from a template'))}${sbt('Name…', false, 'vname', v.id)}${v.id === V.at ? '' : sbt('Delete', false, 'vdel', v.id, tip('Forget this version; the ones made from it keep their place in the tree'))}</div></div>`;
  })();
  const branches = new Set(V.L.map(v => v.col)).size;
  const foot = `<div class="hfoot"><span>${V.L.length} versions · ${branches} branch${branches > 1 ? 'es' : ''} · ${180 + V.L.length * 26} KB, the audio shared</span></div>`;
  return `<div class="vlist">${graph}${nowRow}${list}</div>${pick}${foot}`;
}
const hViewBar = () => `<div class="hview">${sbt('Steps', S.vers.view === 'steps', 'hview', 'steps', tip('Every undo step since the project was opened'))}${sbt('Versions', S.vers.view === 'versions', 'hview', 'versions', tip('The versions of the project, kept until you delete them'))}</div>`;
const renderHistorySteps = renderHistory;
renderHistory = () => S.vers.view === 'versions'
  ? `<div class="lower hist" data-zone="versions">${hViewBar()}${renderVersions()}</div>`
  : renderHistorySteps().replace('<div class="hlist">', hViewBar() + '<div class="hlist">');

// a new version, a child of the one the project is at
function vMake(d, extra = {}) {
  const V = S.vers, id = Math.max(...V.L.map(v => v.id)) + 1;
  V.L.push({ id, t: vClock(), d, parent: V.at, col: vColFor(V.at), ...extra }); V.at = id; V.changed = 0; return id;
}
Object.assign(ACT2, {
  hview: v => { S.vers.view = v; S.vers.naming = null; render(); },
  vsel: v => { if (S.vers.naming != null) return; S.vers.sel = v === 'now' ? 'now' : +v; render(); },
  vstar: (v, t, el, e) => { if (e) e.stopPropagation(); const x = vById(+v); x.star = !x.star; S.msg = x.star ? `Starred “${vTitle(x)}”: it is never thinned out` : `“${vTitle(x)}” is no longer starred`; render(); },
  vsave: (v, t, el, e) => { if (e) e.stopPropagation(); const V = S.vers; V.view = 'versions';
    const branching = V.L.some(x => x.parent === V.at);
    const id = vMake(V.changed ? 'Pan of Guitar Left · Vocal: 2 items moved · 5 more' : 'Nothing changed'); V.sel = id; V.naming = id;
    S.msg = branching ? `A new branch: “${vTitle(vById(vById(id).parent))}” had a version after it already — name it, or Enter to leave it said by its changes` : 'Made a version — name it, or Enter to leave it said by its changes';
    if (!S.task.history) S.task.history = { x: 900, y: 70 };
    render(); const inp = win.querySelector('input.vname'); if (inp) inp.focus(); },
  vname: v => { S.vers.naming = +v; render(); const inp = win.querySelector('input.vname'); if (inp) { inp.focus(); inp.select(); } },
  vgo: v => { const V = S.vers, to = vById(+v), was = V.changed;
    if (was) { vMake(`Before going to “${vTitle(to)}”`, { auto: 'before going back' }); }
    V.at = to.id; V.changed = 0; V.sel = to.id;
    S.msg = `Went to “${vTitle(to)}”, as one undo step: ⌘Z comes back${was ? '; what you had is a version of its own' : ''}. A version made from here starts a branch`; render(); },
  vcopy: v => { const x = vById(+v); S.msg = `Opens “${vTitle(x)}” as a project of its own, “Idea — ${vTitle(x)}”, beside this one: its audio linked, not copied`; render(); },
  vtake: v => { const x = vById(+v); S.msg = `Take tracks from “${vTitle(x)}”: the list Import tracks shows, the tracks as they were then, put in beside what is there now`; render(); },
  vdel: v => { const V = S.vers, x = vById(+v); V.L.forEach(c => { if (c.parent === x.id) c.parent = x.parent; }); V.L.splice(V.L.indexOf(x), 1); V.sel = V.at; S.msg = `Deleted the version “${vTitle(x)}”; the versions made from it stay in the tree`; render(); },
});
// the name field: Enter keeps the name, Esc leaves the version said by its changes; ⌥⌘S makes a version
win.addEventListener('keydown', e => {
  if (e.target.matches && e.target.matches('input.vname')) {
    e.stopImmediatePropagation();
    if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); const x = vById(S.vers.naming), nm = e.target.value.trim(); if (e.key === 'Enter' && nm) x.name = nm; S.vers.naming = null; S.msg = x.name ? `Named the version “${x.name}”` : `The version is said by what it changed: “${x.d}”`; render(); }
    return;
  }
  if (e.metaKey && e.altKey && e.code === 'KeyS') { e.preventDefault(); e.stopImmediatePropagation(); ACT2.vsave(); }
}, true);
const resetExtrasVs = resetExtras;
resetExtras = () => { resetExtrasVs(); vReset(); };

const vDemo = () => { calm(); S.playing = false; S.recording = false; S.lower = false; vReset(); S.vers.view = 'versions'; S.task.history = { x: 880, y: 60 }; };
Object.assign(DEMOS, {
  versions: () => { vDemo(); S.vers.sel = 2; S.msg = 'Versions: a tree of what you kept, newest at the top. Pick one to see what differs from now'; },
  versiongo: () => { vDemo(); ACT2.vgo('2'); },
  versionbranch: () => { vDemo(); ACT2.vgo('5'); S.vers.changed = 3; ACT2.vsave(); },
});
