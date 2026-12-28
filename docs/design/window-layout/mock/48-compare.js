// The mock of the window, 48: an effect with and without, equally loud (proposal, #compare). A/B in an fx window's bar
// opens a line under it: With | Without, and how much Without is turned up or down so that both are as loud. The
// effect keeps running while you compare; both are measured over the same passage. B goes from one to the other.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.plugwin .pt .abb { width: auto; padding: 0 5px; font: 600 10px var(--f-mono); letter-spacing: .02em; color: var(--dim); }
.plugwin .pt .abb.on { color: var(--accent); background: color-mix(in srgb, var(--accent) 18%, transparent); }
.abline { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 8px; border-bottom: 1px solid var(--line); background: color-mix(in srgb, var(--accent) 9%, var(--panel)); }
.abseg { flex: none; display: flex; background: var(--groove); border-radius: 5px; padding: 2px; }
.abseg button { all: unset; box-sizing: border-box; height: 18px; padding: 0 7px; border-radius: 4px; font-size: 11px; color: var(--dim); cursor: pointer; }
.abseg button.on { background: var(--accent); color: var(--bg); font-weight: 600; }
.abseg button:focus-visible { outline: 1px solid var(--accent); }
.abmatch { margin-left: auto; white-space: nowrap; font: 10.5px var(--f-mono); color: var(--dim); }
.abmatch.wait { color: var(--faint); font-family: inherit; }
.abtag { flex: none; margin-left: auto; min-width: 13px; box-sizing: border-box; overflow: visible; text-align: center; border-radius: 3px; background: var(--accent); color: var(--bg); font: 600 9px/13px var(--f-mono); }
</style>`);

// what each effect makes of the loudness here, dB: made up, as the engine would measure it
const AB_DB = { Compressor: 4.2, EQ: 1.6, Delay: .8, Gate: -.6, Saturator: 5.1, Reverb: 1.9, 'Helix Native': 6.3 };
const AB = { shown: false, key: null, dry: false, heard: 0 }; // shown: only on its own card while it is a proposal; the fx compared, whether it is heard without, seconds heard
const abFx = () => { if (!AB.key) return null; const [tid, v] = AB.key.split(':'); return byId(tid).fx[+v]; };
const abReady = () => AB.heard >= 1.5;
const abGain = () => { const f = abFx(), d = f ? AB_DB[f.n] ?? 1 : 0; return `${d < 0 ? '−' : '+'}${Math.abs(d).toFixed(1)} dB`; };
const abCan = f => f && !['Tuner', 'Analyser', 'Loudness'].includes(f.n);
function abSay() { const f = abFx(), t = byId(AB.key.split(':')[0]);
  S.msg = AB.dry ? `${t.name} without ${f.n}${abReady() ? `, ${abGain()} to be as loud` : ''}` : `${t.name} with ${f.n}, as it is in the mix`; }
function abOpen(key) { if (AB.key === key) { AB.key = null; S.msg = 'Compared: the effect is as it was'; } else { Object.assign(AB, { key, dry: false, heard: 0 }); S.msg = 'Play the passage: B goes between with and without'; } render(); }
function abFlip(dry = !AB.dry) { AB.dry = dry; abSay(); render(); }
Object.assign(ACT2, { abopen: v => { closeFloats(); if (!S.plugwins.some(p => p.key === v)) openPlug(v.split(':')[0], +v.split(':')[1]); abOpen(v); }, abside: v => abFlip(v === 'dry') });

const abMatch = () => !abReady() ? `<span class="abmatch wait" ${tip('Both are measured once a second and a half of sound has played')}>${S.playing ? 'measuring…' : 'play to match'}</span>`
  : `<span class="abmatch" ${tip(`Without it is turned ${abGain()[0] === '−' ? 'down' : 'up'} by this much, only while you compare`)}>${AB.dry ? '' : 'w/o '}${abGain()}</span>`;
const drawPlugWinBeforeAb = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeAb(p); // eslint-disable-line no-func-assign
  const f = p.v !== 'inst' && byId(p.t).fx[p.v]; if (!AB.shown || !abCan(f)) return;
  const w = [...win.querySelectorAll('.plugwin')].find(d => d.dataset.pw === p.key); if (!w) return;
  const on = AB.key === p.key;
  w.querySelector('.pt .byp').insertAdjacentHTML('afterend', `<button class="b abb ${on ? 'on' : ''}" data-act="abopen" data-v="${p.key}" ${tip(on ? 'Stop comparing' : 'Compare with and without it, equally loud', '', 'fx.compare')}>A/B</button>`);
  if (on) w.querySelector('.pt').insertAdjacentHTML('afterend', `<div class="abline"><span class="abseg"><button class="${AB.dry ? '' : 'on'}" data-act="abside" data-v="wet" ${tip('Hear it with the effect', 'B', 'fx.compare_flip')}>With</button><button class="${AB.dry ? 'on' : ''}" data-act="abside" data-v="dry" ${tip('Hear it without, equally loud', 'B', 'fx.compare_flip')}>Without</button></span>${abMatch()}</div>`);
};
// wherever a chain is listed, the fx compared says so
const renderBeforeAb = render;
render = () => { renderBeforeAb(); if (!AB.key) return; // eslint-disable-line no-func-assign
  if (!S.plugwins.some(p => p.key === AB.key)) { AB.key = null; return; } // its window closed: over
  const [tid, v] = AB.key.split(':'); win.querySelectorAll(`.slot[data-t="${tid}"][data-v="${v}"], .irow[data-t="${tid}"][data-v="${v}"]`).forEach(s => s.insertAdjacentHTML('beforeend', `<span class="abtag">${AB.dry ? 'B' : 'A'}</span>`)); };
// its line's menu has it too
window.addEventListener('contextmenu', e => { if (!AB.shown || !win.contains(e.target)) return; const line = e.target.closest('.irow[data-act="plug"], .slot[data-act="plug"], .slot[data-act="params"]'); if (!line || line.dataset.v === undefined || line.dataset.v === 'inst') return;
  const key = `${line.dataset.t}:${line.dataset.v}`; if (!abCan(byId(line.dataset.t).fx[+line.dataset.v])) return;
  setTimeout(() => { const by = [...win.querySelectorAll('.menu .mi')].find(m => /^(Bypass|Turn on)/.test(m.textContent.trim())); if (!by) return;
  by.insertAdjacentHTML('afterend', `<div class="mi" data-act="abopen" data-v="${key}">${AB.key === key ? 'Stop comparing' : 'Compare with and without it'}</div>`); }, 0); }, true); // after the line's own menu has opened
win.addEventListener('keydown', e => { if (!AB.key || e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'b') return; e.preventDefault(); e.stopImmediatePropagation(); abFlip(); }, true);
{
  const tickWas = extraTick;
  extraTick = dt => { tickWas(dt); if (!AB.key || !S.playing || abReady()) return; AB.heard += dt; if (abReady()) { abSay(); render(); } }; // eslint-disable-line no-func-assign
}
{ const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(AB, { shown: false, key: null, dry: false, heard: 0 }); }; } // eslint-disable-line no-func-assign

function abDemo(tid, v, heard, dry, msg) { calm(); AB.shown = true; S.sel = new Set([tid]); S.pathSel = new Set([tid]); openPlug(tid, v); Object.assign(S.plugwins[0], { x: 560, y: 150 });
  Object.assign(AB, { key: `${tid}:${v}`, dry, heard }); if (msg) S.msg = msg; else abSay(); S.pos = 18.2; S.playFrom = 18.2; S.playing = true; }
Object.assign(DEMOS, {
  abwith: () => abDemo('vox', 1, 2, false),
  abwithout: () => abDemo('vox', 1, 2, true),
  abstart: () => { abDemo('vox', 1, 0, false, 'Play the passage: B goes between with and without'); S.playing = false; },
  abplug: () => abDemo('gl', 0, 2, true),
});
