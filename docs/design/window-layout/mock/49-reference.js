// The mock of the window, 49: a finished recording to hold the mix against (proposal, #reference). Ref in the monitor
// section plays a passage of it in the mix's place, as loud as the mix, past the master's fx and through the same
// monitor fx. The song waits where it was and goes on from there. Never in a render.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.lcd.ref { background: color-mix(in srgb, var(--ref) 20%, var(--groove)); box-shadow: inset 0 0 0 1px var(--ref); }
.lcd.ref .big { font: 600 13px/18px inherit; font-family: inherit; color: var(--text); letter-spacing: 0; max-width: 150px; overflow: hidden; text-overflow: ellipsis; }
.lcd.ref .lbl { color: var(--text); }
.win { --ref: #3f8f8a; }
.word.refon, .win .strip.mon .sbt.refon { background: var(--ref); color: #fff; }
.rfbar { position: absolute; z-index: 8; left: 50%; bottom: 12px; transform: translateX(-50%); display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 6px 0 12px; border-radius: 8px; background: var(--ref); color: #fff; font-size: 12px; box-shadow: var(--shadow); white-space: nowrap; }
.rfbar b { font-weight: 600; } .rfbar .m { font: 11px var(--f-mono); opacity: .85; }
.rfbar button { all: unset; height: 22px; padding: 0 9px; border-radius: 5px; background: rgba(255,255,255,.2); cursor: pointer; font-weight: 600; } .rfbar button:hover { background: rgba(255,255,255,.32); }
.win.hearref .rows { opacity: .45; } .win.hearref .playhead { opacity: .5; }
.owin[data-ow="ref"] .ot .where { display: none; }
.rfw { flex: 1; display: flex; flex-direction: column; gap: 10px; padding: 12px; background: var(--panel); min-height: 0; }
.rftop { display: flex; align-items: center; gap: 12px; }
.rfseg { display: flex; background: var(--groove); border-radius: 7px; padding: 3px; }
.rfseg button { all: unset; box-sizing: border-box; height: 26px; min-width: 84px; padding: 0 12px; text-align: center; border-radius: 5px; font-size: 12.5px; color: var(--dim); cursor: pointer; }
.rfseg button.on { background: var(--accent); color: var(--bg); font-weight: 600; } .rfseg button.ref.on { background: var(--ref); color: #fff; }
.rftop .m { font: 11px var(--f-mono); color: var(--dim); } .rftop kbd { margin-left: auto; }
.rfwave { position: relative; height: 92px; background: var(--groove); border-radius: 6px; overflow: hidden; cursor: ew-resize; touch-action: none; }
.rfwave svg { position: absolute; inset: 0; width: 100%; height: 100%; }
.rfwave .pass { position: absolute; top: 0; bottom: 0; background: color-mix(in srgb, var(--ref) 24%, transparent); border: solid var(--ref); border-width: 0 2px; }
.rfwave .pass span { position: absolute; top: 3px; left: 5px; font: 10px var(--f-mono); color: var(--text); white-space: nowrap; }
.rfwave .ph { position: absolute; top: 0; bottom: 0; width: 1px; background: var(--text); }
.rflist { display: grid; gap: 2px; font-size: 12px; }
.rflist .r { display: flex; align-items: center; gap: 8px; height: 26px; padding: 0 8px; border-radius: 5px; cursor: pointer; } .rflist .r:hover, .rflist .r.on { background: var(--btn); }
.rflist .r .n { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .rflist .r .l { font: 10.5px var(--f-mono); color: var(--dim); }
.rflist .r.add { color: var(--dim); }
.rflist .r button { all: unset; color: var(--faint); padding: 0 3px; } .rflist .r button:hover { color: var(--text); }
</style>`);

const RF0 = () => ({ shown: false, on: false, i: 0, at: 0, mixed: true, saved: null, list: [
  { n: 'Opening track, last album.wav', len: 252, lufs: -9.1, a: 62, b: 86, seed: 3 },
  { n: 'Quiet one with the big chorus.flac', len: 318, lufs: -12.4, a: 140, b: 171, seed: 8 }] });
const RF = RF0(); // shown: only on its own card while it is a proposal
const RF_MIX = -14.2; // the mix as it was last heard, LUFS
const rfCur = () => RF.list[RF.i];
const rfTime = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
const rfDb = r => { const d = RF_MIX - r.lufs; return `${d < 0 ? '−' : '+'}${Math.abs(d).toFixed(1)} dB`; };
const rfName = r => r.n.replace(/\.\w+$/, '');
function rfHear(on) {
  if (on && !rfCur()) { S.wopen.ref = true; S.msg = 'Drop a recording here to hold the mix against'; return render(); }
  if (S.recording && on) { S.msg = 'Not while recording'; return render(); }
  if (on === RF.on) return; RF.on = on;
  if (on) { RF.saved = { pos: S.pos, from: S.playFrom }; if (RF.at < rfCur().a || RF.at > rfCur().b) RF.at = rfCur().a; S.msg = `You hear ${rfName(rfCur())}, ${rfDb(rfCur())} to be as loud as the mix`; }
  else { if (RF.saved) { S.pos = RF.saved.pos; S.playFrom = RF.saved.from; } S.msg = 'Back to the mix, where you left it'; }
  render();
}
Object.assign(ACT2, {
  rfon: v => rfHear(v === undefined || v === '' ? !RF.on : v === 'ref'),
  rfwin: () => { S.wopen.ref = !S.wopen.ref; closeFloats(); render(); },
  rfpick: v => { RF.i = +v; RF.at = rfCur().a; S.msg = `Reference: ${rfName(rfCur())}`; render(); },
  rfrm: v => { RF.list.splice(+v, 1); RF.i = 0; if (!RF.list.length) RF.on = false; render(); },
  rfadd: () => { if (RF.list.length < 4) RF.list.push({ n: `Another record ${RF.list.length + 1}.wav`, len: 240, lufs: -10.6, a: 40, b: 70, seed: 12 + RF.list.length }); RF.i = RF.list.length - 1; render(); },
});
function rfWave(r) { let d = ''; for (let x = 0; x < 300; x++) { const s = x / 300, h = (.35 + .3 * Math.sin(s * 9 + r.seed) ** 2 + (s > .22 && s < .4 || s > .55 && s < .75 ? .25 : 0)) * (.7 + .3 * Math.abs(Math.sin(x * 12.9898 * r.seed))); d += `M${x + .5} ${46 - h * 42}V${46 + h * 42}`; }
  return `<svg viewBox="0 0 300 92" preserveAspectRatio="none"><path d="${d}" stroke="var(--dim)" stroke-width=".8" fill="none"/></svg>`; }
function rfWindow() {
  const r = rfCur();
  return `<div class="rfw"><div class="rftop"><span class="rfseg"><button class="${RF.on ? '' : 'on'}" data-act="rfon" data-v="mix" ${tip('Hear the mix', '⇧B', 'monitor.toggle_reference')}>Mix</button><button class="ref ${RF.on ? 'on' : ''}" data-act="rfon" data-v="ref" ${tip('Hear the reference in its place', '⇧B', 'monitor.toggle_reference')}>Reference</button></span>${r ? `<span class="m" ${tip(`The passage is ${r.lufs.toFixed(1)} LUFS, the mix as last heard ${RF_MIX.toFixed(1)}: only the reference is turned`)}>${rfDb(r)} to match</span>` : ''}<kbd>⇧B</kbd></div>
    ${r ? `<div class="rfwave" ${tip('Drag to choose the passage that repeats')}>${rfWave(r)}<div class="pass" style="left:${r.a / r.len * 100}%;width:${(r.b - r.a) / r.len * 100}%"><span>${rfTime(r.a)} – ${rfTime(r.b)}</span></div><div class="ph" style="left:${RF.at / r.len * 100}%"></div></div>` : ''}
    <div class="rflist">${RF.list.map((x, i) => `<div class="r ${i === RF.i ? 'on' : ''}" data-act="rfpick" data-v="${i}"><span class="n">${esc(x.n)}</span><span class="l">${x.lufs.toFixed(1)} LUFS</span><button data-act="rfrm" data-v="${i}" ${tip('Take it off the list; the file stays')}>${ic('close', 's12')}</button></div>`).join('')}<div class="r add" data-act="rfadd">+ Add a recording, or drop one here</div></div></div>`;
}
const drawWindowsBeforeRf = drawWindows;
drawWindows = () => { drawWindowsBeforeRf(); if (S.wopen.ref) { S.task.ref = S.task.ref || { x: 420, y: 130 }; owin('ref', 'Reference', S.task.ref, 480, 292, rfWindow(), 'task'); } }; // eslint-disable-line no-func-assign
const rfTip = () => tip(RF.on ? 'Back to the mix' : 'Hear the reference in the mix’s place — right click for its window', '⇧B', 'monitor.toggle_reference');
const pinnedBeforeRf = pinnedHTML;
pinnedHTML = () => !RF.shown ? pinnedBeforeRf() : pinnedBeforeRf().replace(/(data-v="swap"[^>]*>Swap<\/button>)/, `$1<button class="word ${RF.on ? 'refon' : ''}" data-act="rfon" data-rf="1" ${rfTip()}>Ref</button>`); // eslint-disable-line no-func-assign
const monitorStripBeforeRf = monitorStrip;
monitorStrip = () => !RF.shown ? monitorStripBeforeRf() : monitorStripBeforeRf().replace('<div class="slot add"', `<button class="sbt ${RF.on ? 'refon' : ''}" data-act="rfon" data-rf="1" ${rfTip()}>Ref</button><div class="slot add"`); // eslint-disable-line no-func-assign
const renderBeforeRf = render;
render = () => { renderBeforeRf(); win.classList.toggle('hearref', RF.on); if (!RF.on) return; const r = rfCur(); // eslint-disable-line no-func-assign
  const l = win.querySelector('.lcd'); if (l) { l.classList.add('ref'); l.innerHTML = `<div class="col"><span class="lbl">reference</span><span class="big">${esc(rfName(r))}</span></div><div class="col"><span class="lbl">time</span><span class="small" id="rfAt">${rfTime(RF.at)}</span></div>`; }
  const a = win.querySelector('.arrange'); if (a) a.insertAdjacentHTML('beforeend', `<div class="rfbar" style="bottom:${(win.querySelector('.pinned')?.offsetHeight || 0) + 12}px"><span>You hear <b>${esc(rfName(r))}</b>, not the mix</span><span class="m">${rfDb(r)}</span><button data-act="rfon" data-v="mix">Back to the mix</button></div>`); };
win.addEventListener('contextmenu', e => { if (!e.target.closest('[data-rf]')) return; e.preventDefault(); e.stopImmediatePropagation(); S.wopen.ref = true; render(); }, true);
win.addEventListener('keydown', e => { if (e.target.tagName === 'INPUT' || !RF.shown || e.metaKey || e.ctrlKey || e.altKey || !e.shiftKey || e.key.toLowerCase() !== 'b') return; e.preventDefault(); e.stopImmediatePropagation(); rfHear(!RF.on); }, true);
// the passage, dragged over the waveform
{
  let from = null; const at = e => { const w = win.querySelector('.rfwave').getBoundingClientRect(); return clamp((e.clientX - w.left) / w.width, 0, 1) * rfCur().len; };
  const show = () => { const r = rfCur(), p = win.querySelector('.rfwave .pass'); if (!p) return; p.style.left = r.a / r.len * 100 + '%'; p.style.width = (r.b - r.a) / r.len * 100 + '%'; p.firstChild.textContent = `${rfTime(r.a)} – ${rfTime(r.b)}`; };
  win.addEventListener('pointerdown', e => { if (!e.target.closest('.rfwave') || e.button) return; e.stopPropagation(); from = at(e); }, true);
  window.addEventListener('pointermove', e => { if (from == null || !win.querySelector('.rfwave')) return; const t = at(e), r = rfCur(); if (Math.abs(t - from) < 2) return; r.a = Math.min(t, from); r.b = Math.max(t, from); show(); });
  window.addEventListener('pointerup', () => { if (from == null) return; from = null; RF.at = rfCur().a; render(); });
}
{ // while the reference sounds the song stands still
  const tickWas = extraTick;
  extraTick = dt => { tickWas(dt); if (!RF.on) return; const r = rfCur(); if (S.playing) { S.pos = RF.saved.pos - dt * S.bpm / 240; RF.at += dt; if (RF.at >= r.b) RF.at = r.a; } // eslint-disable-line no-func-assign
    const t = win.querySelector('#rfAt'), p = win.querySelector('.rfwave .ph'); if (t) t.textContent = rfTime(RF.at); if (p) p.style.left = RF.at / r.len * 100 + '%'; };
}
{ const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(RF, RF0()); S.wopen.ref = false; S.task.ref = null; win.classList.remove('hearref'); }; } // eslint-disable-line no-func-assign

function rfDemo(on, wopen) { calm(); RF.shown = true; S.loop = false; S.pos = 18.4; S.playFrom = 18; S.playing = true; S.wopen.ref = wopen; RF.on = on; RF.at = rfCur().a + 5; if (on) { RF.saved = { pos: S.pos, from: S.playFrom }; S.msg = `You hear ${rfName(rfCur())}, ${rfDb(rfCur())} to be as loud as the mix`; } else S.msg = 'Ref in the monitor section, or ⇧B, plays the reference in the mix’s place'; }
Object.assign(DEMOS, {
  refon: () => rfDemo(true, false), refwin: () => rfDemo(true, true), refmix: () => rfDemo(false, true),
});
