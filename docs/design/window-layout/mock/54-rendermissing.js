// The mock of the window, 54: Render says what is missing before it starts (proposal, #rendermissing). What a ticked
// file would play and cannot is listed over the files, each with where it is heard and what helps; Render then asks
// before it goes on without. Only what a file hears counts: a .mid misses nothing, and unticking a source takes its
// lines away. A row of the settings, kept with a preset: ask, or do not render at all.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.rlack { display: grid; gap: 1px; margin-bottom: 10px; border-radius: 6px; background: color-mix(in srgb, var(--armed) 7%, var(--panel)); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--armed) 45%, var(--line)); padding: 7px 10px 8px; }
.rlack h6 { margin: 0 0 3px; font: 600 12px var(--f-ui); color: var(--text); }
.rlack .ln { display: flex; align-items: center; gap: 8px; padding: 4px 0; border-top: 1px solid color-mix(in srgb, var(--armed) 18%, var(--line)); }
.rlack .ln > div { flex: 1; min-width: 0; } .rlack b { font: 500 12px var(--f-ui); color: var(--text); } .rlack small { display: block; font-size: 11px; color: var(--dim); }
.rlack .ask { display: flex; gap: 6px; align-items: center; padding-top: 8px; border-top: 1px solid color-mix(in srgb, var(--armed) 18%, var(--line)); } .rlack .ask .sbt { height: 24px; padding: 0 12px; font-size: 12px; }
.rgosub { margin-top: 5px; font-size: 11px; color: var(--armed); } .rfile .lk1 { color: var(--armed); font-size: 11px; white-space: nowrap; }
</style>`);

const RM = { on: false, ask: false, fixed: new Set() };
// what is missing: what it is, what becomes of it, whose it is (none: the master's), and what helps
const RMISS = [
  { id: 'verse', n: 'Vocal verse 2.wav', why: 'A recording that is not where it was: silent', t: ['vox'], fix: 'Find…', done: 'Found it in ~/Desktop/vocals and relinked it' },
  { id: 'hall', n: 'Big hall.wav', why: 'The response of the Convolution reverb: the reverb is silent', t: ['fx'], fix: 'Find…', done: 'Found it in ~/Downloads and relinked it' },
  { id: 'ezd', n: 'EZdrummer 3', why: 'A plug-in that is not installed: its notes are silent', t: ['drums'], fix: 'Show', done: '' },
];
const rmFeeds = (src, tid) => src === 'master' || src === tid || byId(tid).parent === src || (src === 'fx' && byId(tid).sends.some(s => s.to === 'fx'));
const rmSrcs = m => [...S.rtick].map(k => k.split(':')[0]).filter(src => m.t.some(t => rmFeeds(src, t)));
const rmNow = () => RM.on && (S.rset.MIDI ?? 0) !== 2 ? RMISS.filter(m => !RM.fixed.has(m.id) && rmSrcs(m).length) : [];
const rmStop = () => (S.rset.Missing ?? 0) === 1;

function rmBox() {
  const L = rmNow(), all = S.rtick.size; if (!L.length) return '';
  const heard = m => { const n = rmSrcs(m).length; return n === all ? (all === 1 ? 'in the file' : `in all ${all} files`) : `in ${n} of ${all} files`; };
  return `<div class="rlack"><h6>${L.length === 1 ? 'One thing is' : `${L.length} things are`} missing</h6>${L.map(m => `<div class="ln"><div><b>${esc(m.n)}</b><small>${m.why}</small><small>${m.t.map(t => esc(byId(t).name)).join(', ')} · ${heard(m)}</small></div><button class="sbt" data-act="rmfix" data-v="${m.id}">${m.fix}</button></div>`).join('')}
    ${RM.ask ? `<div class="ask"><button class="sbt on" data-act="rmgo">Render without ${L.length === 1 ? 'it' : 'them'}</button><button class="sbt" data-act="rmno">Don’t render</button></div>` : ''}</div>`;
}
const renderRenderRm = renderRender;
renderRender = () => { // eslint-disable-line no-func-assign
  const html = renderRenderRm(); if (!RM.on) return html;
  const d = document.createElement('div'); d.innerHTML = html; const L = rmNow();
  const go = d.querySelector('.rgo'), out = d.querySelector('.rout');
  go.insertAdjacentHTML('beforebegin', `<div class="rrow"><span>Missing</span><div>${sbt('Ask first', !rmStop(), 'rset', 'Missing:0', tip('Something a file needs is not there: say so, and render without it when you say so'))}${sbt('Don’t render', rmStop(), 'rset', 'Missing:1', tip('Nothing is written while something is missing: for a preset you deliver with'))}</div></div>`);
  if (L.length && rmStop()) { go.setAttribute('aria-disabled', 'true'); go.insertAdjacentHTML('afterend', '<div class="rgosub">Not while something is missing</div>'); }
  out.children[0].insertAdjacentHTML('beforebegin', rmBox());
  return d.innerHTML;
};
{
  const go = ACT2.rgo;
  Object.assign(ACT2, {
    rgo: (...a) => { const L = rmNow(); if (!L.length) return go(...a); if (rmStop()) { S.msg = `Not rendered: ${L.map(m => m.n).join(', ')} missing`; return render(); } RM.ask = true; S.msg = 'Nothing is written yet'; render(); },
    rmgo: () => { const L = rmNow(); RM.ask = false; go(); S.msg = `Rendering without ${L.map(m => m.n).join(', ')}`; render(); },
    rmno: () => { RM.ask = false; S.msg = 'Not rendered'; render(); },
    rmfix: v => { const m = RMISS.find(x => x.id === v); if (m.done) { RM.fixed.add(v); S.msg = m.done; } else { S.sel = new Set(m.t); S.msg = `${m.n}, on ${byId(m.t[0]).name}: install it, or replace it with an instrument you have`; } if (!rmNow().length) RM.ask = false; render(); },
  });
  const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(RM, { on: false, ask: false, fixed: new Set() }); S.rset.Missing = 0; S.rset.MIDI = 0; }; // eslint-disable-line no-func-assign
}
const rmOpen = ticks => { rPlusDemo(); RM.on = true; S.rset.MIDI = 0; S.rset.Missing = 0; S.rtick = new Set(ticks); TASKS.render[2] = 590; S.task.render.y = 60; };
Object.assign(DEMOS, {
  rmiss: () => { rmOpen(['master:song', 'drums:song', 'bass:song', 'vox:song']); S.msg = 'What the ticked files need and cannot have, before anything is written'; },
  rmissask: () => { rmOpen(['master:song', 'drums:song', 'bass:song', 'vox:song']); RM.ask = true; S.msg = 'Nothing is written yet'; },
  rmissstop: () => { rmOpen(['master:song', 'vox:song']); S.rset.Missing = 1; S.msg = 'A preset you deliver with: nothing is written while something is missing'; },
  rmissone: () => { rmOpen(['bass:song', 'vox:song']); S.msg = 'Only what these two files hear: EZdrummer 3 is not in them'; },
  rmissmidi: () => { rmOpen(['drums:song', 'bass:song']); S.rset.MIDI = 2; S.msg = 'MIDI alone misses nothing'; },
});
