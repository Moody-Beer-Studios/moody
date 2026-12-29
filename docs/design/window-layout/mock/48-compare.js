// The mock of the window, 48: two settings of an effect, and its level matched to what goes into it (proposal, #compare).
// A | B in an fx window's bar: B begins as a copy of A, and the one you hear is the one in the song. Match, on the
// effect's own level row (one is added where it has none), listens and sets the level so that the effect comes out as
// loud as what goes in: then A, B and the bypass circle are all equally loud. The number stays until a setting changes.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.abseg { flex: none; display: flex; margin: 0 2px; background: var(--groove); border-radius: 5px; padding: 2px; }
.win .plugwin .pt .abseg button { all: unset; box-sizing: border-box; width: 18px; height: 16px; border-radius: 4px; text-align: center; font: 600 10px/16px var(--f-mono); color: var(--dim); cursor: pointer; }
.win .plugwin .pt .abseg button.none { color: var(--faint); font-weight: 400; }
.win .plugwin .pt .abseg button:hover { color: var(--text); }
.win .plugwin .pt .abseg button.on { background: var(--accent); color: var(--bg); }
.abseg button:focus-visible { outline: 1px solid var(--accent); }
.plugwin.abnarrow .pt .chip { font-size: 0; gap: 0; }
.abfoot { padding: 5px 10px 6px; border-top: 1px solid var(--line); }
.nxr .v.abwait { color: var(--accent); font-family: var(--f-ui); }
</style>`);

const AB = { shown: false }; // only on its own card while it is a proposal
const AB_SETTLE = 1.5; // seconds of sound Match listens for
const abLevelRow = bar('lvl', 'Level', 'db', -24, 24, 0, { sw: 'Match' });
const abFxOf = key => { const [tid, v] = key.split(':'); return v === 'inst' ? null : byId(tid).fx[+v]; };
const abKey = f => f.n === 'Compressor' ? 'make' : f.n === 'Saturator' ? 'out' : 'lvl';
const abVals = f => f.nx || (f.own = f.own || { lvl: 0 }); // a plug-in's settings are its own; its level is Moody's
// what would make it as loud as what goes in, dB: made up from the settings here, measured in Moody
function abNeeds(f) { const v = abVals(f);
  if (f.n === 'Compressor') return Math.round(clamp(Math.max(0, -8 - v.thr) * (1 - 1 / v.ratio) * .56, 0, 24) * v.mix / 10) / 10;
  if (f.n === 'Delay') return Math.round(-v.mix * .36) / 10;
  return v.b ? -3.8 : -6.3; }
const abCan = f => f && !['Tuner', 'Analyser', 'Loudness'].includes(f.n);

function abMatchCell(v, key, txt) { const wait = v.match && v.heard < AB_SETTLE;
  return `<button class="nxsw ${v.match ? 'on' : ''}" data-act="abmatch" data-v="${key}" ${tip(v.match ? 'Match is on: after a change it listens again. A drag on the level turns it off' : 'Listen, and set this so that the effect comes out as loud as what goes in', '', 'fx.match_level')}>Match</button><span class="v ${wait ? 'abwait' : ''}">${wait ? (S.playing ? 'listening…' : 'play to match') : txt}`; }

const drawPlugWinBeforeAb = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeAb(p); // eslint-disable-line no-func-assign
  const f = abFxOf(p.key); if (!AB.shown || !abCan(f)) return;
  const w = [...win.querySelectorAll('.plugwin')].find(d => d.dataset.pw === p.key); if (!w) return;
  const side = f.side || 'A', two = !!f.other;
  if (!f.plug) { w.style.width = Math.max(parseFloat(w.style.width), 236) + 'px'; w.classList.add('abnarrow'); } // room for A | B beside the name
  w.querySelector('.pt .byp').insertAdjacentHTML('afterend', `<span class="abseg" data-ab="${p.key}">${['A', 'B'].map(s => `<button class="${side === s ? 'on' : two || s === 'A' ? '' : 'none'}" data-act="abside" data-v="${p.key}:${s}" ${tip(s === side ? `Setting ${s}: the one in the song` : two || s === 'A' ? `Go to setting ${s}` : 'A second setting, to begin with a copy of this one', two ? 'B' : '', 'fx.other_setting')}>${s}</button>`).join('')}</span>`);
  if (f.plug) { const v = abVals(f), at = nxPos(abLevelRow, v.lvl) * 100;
    w.insertAdjacentHTML('beforeend', `<div class="abfoot"><div class="nxr"><div class="l"><span class="nm">Level</span>${abMatchCell(v, p.key, NXU.db(v.lvl))}</span></div><div class="g"><i style="left:0;width:${at}%"></i><u style="left:50%"></u></div></div></div>`); }
};
const builtinInnerBeforeAb = builtinInner;
builtinInner = (t, i) => { const f = t.fx[i], html = builtinInnerBeforeAb(t, i); if (!AB.shown || !f || !f.nx) return html; // eslint-disable-line no-func-assign
  return html.replace(/<button class="nxsw[^"]*" data-nxw="(?:make|out|lvl)Sw"[^>]*>[^<]*<\/button><span class="v">([^<]*)/, (_, txt) => abMatchCell(f.nx, `${t.id}:${i}`, txt)); };

const abCopy = v => JSON.parse(JSON.stringify(v));
function abGo(key, side) { const f = abFxOf(key), now = f.side || 'A'; if (side === now) return;
  if (!f.other) { f.other = abCopy(abVals(f)); f.side = side; S.msg = `${f.n}: B begins as a copy of A. Change it, then press B on the keyboard to go between them`; }
  else { const v = abCopy(abVals(f)); if (f.nx) f.nx = f.other; else f.own = f.other; f.other = v; f.side = side; S.msg = `${f.n}: setting ${side}, now the one in the song`; }
  render(); }
function abToggle(key) { const f = abFxOf(key), v = abVals(f); v.match = v.match ? 0 : 1; v.heard = 0; v.lit = null;
  S.msg = v.match ? `${f.n} listens to what goes in and what comes out` : `${f.n}: the level stays where it is`; render(); }
Object.assign(ACT2, { abside: v => { const at = v.lastIndexOf(':'); abGo(v.slice(0, at), v.slice(at + 1)); }, abmatch: abToggle });

function abMenu(key, x, y) { const f = abFxOf(key), side = f.side || 'A', off = side === 'A' ? 'B' : 'A'; closeFloats(); hideTip();
  const el = document.createElement('div'); el.className = 'pop nxlist';
  el.innerHTML = f.other ? `<div class="r" data-do="copy">Copy ${side} to ${off}</div><div class="r" data-do="forget">Forget ${off}</div>` : '<div class="r" data-do="new">New setting B, a copy of this one</div>';
  { const r = win.getBoundingClientRect(); placeFloat(el, x - r.left, y - r.top); }
  el.addEventListener('pointerdown', e => { e.stopPropagation(); e.preventDefault(); const l = e.target.closest('.r'); if (!l) return; el.remove();
    if (l.dataset.do === 'new') return abGo(key, 'B');
    if (l.dataset.do === 'copy') { f.other = abCopy(abVals(f)); S.msg = `${f.n}: ${off} is now the same as ${side}`; } else { f.other = null; f.side = 'A'; S.msg = `${f.n}: one setting again, the one you heard`; }
    render(); });
  el.addEventListener('click', e => e.stopPropagation()); }
window.addEventListener('contextmenu', e => { const s = AB.shown && e.target.closest && e.target.closest('.abseg'); if (!s) return; e.preventDefault(); e.stopImmediatePropagation(); abMenu(s.dataset.ab, e.clientX, e.clientY); }, true);
win.addEventListener('keydown', e => { if (!AB.shown || e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'b') return;
  const p = S.plugwins[S.plugwins.length - 1], f = p && abFxOf(p.key); if (!f || !f.other) return; e.preventDefault(); e.stopImmediatePropagation(); abGo(p.key, f.side === 'B' ? 'A' : 'B'); }, true);

{ // Match listens only while there is sound, sets the level once, and again after a setting changed
  const tickWas = extraTick;
  extraTick = dt => { tickWas(dt); if (!AB.shown || !S.playing) return; // eslint-disable-line no-func-assign
    for (const p of S.plugwins) { const f = abFxOf(p.key); if (!abCan(f)) continue; const v = abVals(f), k = abKey(f); if (!v.match) continue;
      const need = abNeeds(f), draw = () => f.plug ? render() : nxDraw(p.key);
      if (v.lit && v[k] !== v.lit.level) { v.match = 0; setMsg(`${f.n}: the level is set by hand, Match is off`); draw(); continue; }
      if (v.lit && v.lit.need === need) continue;
      if (v.lit) { v.lit = null; v.heard = 0; draw(); }
      if (!f.on) continue;
      v.heard += dt; if (v.heard < AB_SETTLE) continue;
      v[k] = need; v.lit = { need, level: need }; setMsg(`${f.n} comes out as loud as what goes in, at ${NXU.db(need)}`); draw(); } }; }
{ const resetWas = resetExtras; resetExtras = () => { resetWas(); if (AB.shown) { AB.shown = false; NXFX.Delay = NXFX.Delay.filter(r => r.k !== 'lvl'); if (AB.was) { byId('vox').fx = AB.was; AB.was = null; } if (AB.gl) { byId('gl').fx = AB.gl; AB.gl = null; } } }; } // eslint-disable-line no-func-assign

const abMatched = f => { const v = abVals(f), need = abNeeds(f); Object.assign(v, { match: 1, heard: AB_SETTLE, lit: { need, level: need }, [abKey(f)]: need }); return f; };
function abDemo(msg, playing, ...wins) { calm(); AB.shown = true; AB.was = byId('vox').fx; AB.gl = byId('gl').fx;
  NXFX.Delay = [...NXFX.Delay.filter(r => r.k !== 'lvl'), abLevelRow];
  byId('vox').fx = [nxSlot('EQ'), nxSlot('Compressor', { thr: -24, ratio: 4, att: 12, rel: 140 }), nxSlot('Delay', { mix: 22 })];
  byId('gl').fx = byId('gl').fx.map(f => ({ ...f }));
  S.sel = new Set(['vox']); S.pathSel = new Set(['vox']); S.lower = false;
  wins.forEach(([tid, v, x, y]) => { openPlug(tid, v); Object.assign(S.plugwins[S.plugwins.length - 1], { x, y }); });
  S.pos = 18.2; S.playFrom = 18.2; S.playing = playing; S.msg = msg; }
const abTwo = () => { const f = byId('vox').fx[1], a = abCopy(abMatched(f).nx); f.nx = Object.assign(abCopy(a), { thr: -34, ratio: 2, att: 30, lit: null }); abMatched(f); f.other = a; f.side = 'B'; return f; };
Object.assign(DEMOS, {
  abtwo: () => { abDemo('Setting B: press B on the keyboard to go between the two. Both come out as loud as what goes in', true, ['vox', 1, 560, 90]); abTwo(); },
  abmatch: () => { abDemo('Match was pressed: it listens, then sets the make-up. Drag the threshold and it listens again', true, ['vox', 1, 560, 90]); Object.assign(byId('vox').fx[1].nx, { match: 1, heard: 0, lit: null }); },
  abbypass: () => { abDemo('Bypassed, and as loud as with it: the make-up is matched', true, ['vox', 1, 560, 90]); abTwo().on = false; },
  abplug: () => { abDemo('An effect without a level of its own gets a Level row, a plug-in too', true, ['vox', 2, 430, 110], ['gl', 0, 700, 150]); abMatched(byId('vox').fx[2]); abMatched(byId('gl').fx[0]); },
});
