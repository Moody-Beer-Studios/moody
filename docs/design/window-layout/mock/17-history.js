// The mock of the window, 17: the History window (proposal, #history): every undo step, a jump to any,
// one step taken back alone, and the later steps that keep it from going alone.
'use strict';

// What each step changed, as the core would work it out from its copies: a step conflicts with a later
// one when one's key is the other's or lies inside it ('bass' holds 'bass.riff.notes').
const H0 = () => [
  { mark: 'Opened', t: '13:02' },
  { n: 'Add track', on: 'Bass', t: '13:04', k: ['bass'] },
  { n: 'Record', on: 'Vocal take 3', t: '13:06', k: ['vox.take3'] },
  { n: 'Move items', on: 'Vocal take 3', t: '13:09', k: ['vox.take3.pos'] },
  { n: 'Set fade in', on: 'Vocal take 3', t: '13:11', k: ['vox.take3.fade'] },
  { n: 'Pan Guitar Left', on: 'C → L40', t: '13:14', k: ['gl.pan'], what: 'Pan of Guitar Left, C → L40' },
  { n: 'Set track gain', on: 'Guitar Left · −2.5 dB', t: '13:15', k: ['gl.gain'], what: 'Volume of Guitar Left, 0.0 → −2.5 dB' },
  { n: 'Add notes', on: 'Bass riff', t: '13:20', k: ['bass.riff.notes'] },
  { n: 'Quantize notes', on: 'Bass riff', t: '13:22', k: ['bass.riff.notes'] },
  { mark: 'Saved', t: '13:25' },
  { n: 'Set tempo', on: '104 bpm · 9 items', t: '13:31', k: ['tempo', 'vox.take3.pos', 'bass.riff.pos', 'gr.items.pos'] },
  { n: 'Add fx', on: 'Saturator on Bass', t: '13:33', k: ['bass.fx.sat'] },
  { n: 'Set fx parameter', on: 'Saturator · drive', t: '13:36', k: ['bass.fx.sat.drive'] },
  { n: 'Helix Native: Drive', on: 'Guitar Left · 4.5 → 6.2', t: '13:38', k: ['gl.fx.helix'], what: 'Changed in Helix Native’s window: undo loads its old state' },
  { n: 'Pan Guitar Left', on: 'L40 → L100', t: '13:40', k: ['gl.pan'], what: 'Pan of Guitar Left, L40 → L100' },
  { n: 'Rename section', on: 'Riff 1 → Verse', t: '13:41', k: ['sections.riff1'] },
  { n: 'Delete items', on: 'Vocal', t: '13:44', k: ['vox.vocal2'] },
  { n: 'Mute tracks', on: 'Click', t: '13:46', k: ['click.mute'] },
  { n: 'Move items', on: '2 items', t: '13:47', k: ['gr.items.pos'] },
];
S.hist = { L: H0(), at: 16, ask: null, clock: 52 }; // at: the line of the state you are in; ask: a step that cannot go alone
const hTouch = (a, b) => a === b || a.startsWith(b + '.') || b.startsWith(a + '.');
// the later steps, up to the present, that changed what step i changed, and those that changed what they changed
function hLater(i) {
  const H = S.hist, keys = [...H.L[i].k], out = [];
  for (let j = i + 1; j <= H.at; j++) {
    const s = H.L[j]; if (s.mark || s.gone != null || !s.k) continue;
    if (s.k.some(a => keys.some(b => hTouch(a, b)))) { out.push(j); keys.push(...s.k); }
  }
  return out;
}
const hSteps = () => S.hist.L.filter(s => !s.mark).length;
function renderHistory() {
  const H = S.hist, lit = new Set(H.ask ? H.ask.with : []);
  const rows = H.L.map((s, i) => {
    if (s.mark) return `<div class="hmark ${i > H.at ? 'later' : ''}" data-act="histgo" data-v="${i}" ${tip(s.mark === 'Opened' ? 'Go back to the project as it was opened' : 'The project was saved here — a click goes to that state')}><span>${s.mark} ${s.t}</span></div>`;
    const cls = [i === H.at ? 'now' : '', i > H.at ? 'later' : '', s.gone != null ? 'gone' : '', lit.has(i) ? 'clash' : '', H.ask && H.ask.i === i ? 'asked' : ''].join(' ');
    const alone = i <= H.at && s.gone == null && !s.alone ? `<button class="sbt halone" data-act="histalone" data-v="${i}" ${tip('Take back this step only, and keep every later one', '', 'edit.undo_alone')}>Alone</button>` : '';
    const tail = s.gone != null ? `taken back at ${H.L[s.gone].t}` : esc(s.on || '');
    const line = `<div class="hrow ${cls}" data-act="histgo" data-v="${i}" ${tip(s.what || `${s.n}: ${s.on || ''}`, '', 'edit.go_to_step')}><span class="ht">${s.t}</span><span class="hn">${esc(s.n)}</span><span class="ho">${tail}</span>${alone}</div>`;
    if (!H.ask || H.ask.i !== i) return line;
    const n = H.ask.with.length;
    return line + `<div class="hask"><span>${esc(s.what ? s.what.split(',')[0] : s.n)} was changed again by ${n} later step${n > 1 ? 's' : ''}</span><span style="flex:1"></span><button class="sbt on" data-act="histboth" ${tip('Take back this step and the later ones that touched the same thing, as one step')}>${n > 1 ? `Undo all ${n + 1}` : 'Undo both'}</button><button class="sbt" data-act="histcancel">Cancel</button></div>`;
  }).join('');
  const kb = Math.round(hSteps() * 0.66);
  return `<div class="lower hist" data-zone="history"><div class="hlist">${rows}</div><div class="hfoot"><span>${hSteps()} steps · kept with the project · ${kb} KB</span></div></div>`;
}
function hNew(n, on, k, extra = {}) { // a new step forgets the redo side, as any step does
  const H = S.hist; H.L.splice(H.at + 1); H.clock++; H.L.push({ n, on, t: `13:${H.clock}`, k, alone: true, ...extra }); H.at = H.L.length - 1; return H.at;
}
Object.assign(ACT2, {
  histgo: v => { const H = S.hist, i = +v, d = i - H.at; H.ask = null;
    if (d) { H.at = i; const s = H.L[i]; S.msg = d < 0 ? `Back to ${s.mark ? s.mark.toLowerCase() + ' ' + s.t : '“' + s.n + '”'}: ${-d} step${d < -1 ? 's' : ''} undone, each still a step of redo` : `Forward to “${s.n || s.mark}”: ${d} step${d > 1 ? 's' : ''} redone`; }
    render(); },
  histalone: (v, t, el, e) => { if (e) e.stopPropagation(); const H = S.hist, i = +v, later = hLater(i);
    if (later.length) { H.ask = { i, with: later }; S.msg = `“${H.L[i].n}” cannot go alone: a later step changed the same thing`; return render(); }
    const s = H.L[i], at = hNew('Undo alone: ' + s.n, s.on, []); s.gone = at; H.ask = null;
    S.msg = `Took back “${s.n}” alone, as a new step: ⌘Z brings it back`; render(); },
  histboth: () => { const H = S.hist, A = H.ask; if (!A) return; const all = [A.i, ...A.with];
    const at = hNew(`Undo alone: ${H.L[A.i].n} and ${A.with.length} later`, `${all.length} steps`, []); all.forEach(j => H.L[j].gone = at); H.ask = null;
    S.msg = `Took back ${all.length} steps as one new step: ⌘Z brings them back`; render(); },
  histcancel: () => { S.hist.ask = null; render(); },
  histwin: () => { S.task.history = S.task.history ? null : { x: 900, y: 70 }; closeFloats(); render(); },
});
const owcloseWas = ACT2.owclose;
ACT2.owclose = v => { if (v === 'history') { S.task.history = null; return render(); } owcloseWas(v); };
const drawWindowsWas = drawWindows;
drawWindows = () => { drawWindowsWas(); if (S.task.history) owin('history', 'History', S.task.history, 360, 500, renderHistory(), 'task'); };
// ⌥⌘Z shows and hides it, Esc leaves a question
win.addEventListener('keydown', e => {
  if (e.metaKey && e.altKey && e.code === 'KeyZ') { e.preventDefault(); e.stopImmediatePropagation(); ACT2.histwin(); return; }
  if (e.key === 'Escape' && S.hist.ask) { S.hist.ask = null; render(); }
}, true);
Object.assign(DEMOS, {
  history: () => { calm(); S.lower = false; S.hist = { L: H0(), at: 16, ask: null, clock: 52 }; S.task.history = { x: 900, y: 70 }; S.msg = 'A click on a line goes to the state after it; the dim lines are what redo brings back'; },
  historyalone: () => { DEMOS.history(); ACT2.histalone('5'); },
});
