// The mock of the window, 63: the Master and the Monitor as low as they go (#pinned). One line of 24 for both: the master
// in the headers' columns, the monitor beside it, on the lanes' side that was empty, with its switches as words.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.pinned.low { z-index: 4; } .pinned.low .hdr { height: 24px; border-bottom: 0; }
.pinned.low .lvb { touch-action: none; }
.pinned.low .hdr .tfxg { margin-left: 2px; } .pinned.low .lvb b { display: none; }
.pinned.low .pv { font: 11px var(--f-mono); color: var(--dim); margin-right: 4px; visibility: hidden; } .pinned.low .hdr:has(.lvb:hover, .lvb.held) .pv { visibility: visible; } .pinned.low .hdr:has(.lvb.held) .pv { color: var(--text); }
.pinned .pmon .pv { position: absolute; left: 10px; } .pinned.low .pmon:has(.lvb:hover, .lvb.held) .nm { visibility: hidden; }
.pinned .pmon { position: relative; flex: 1; min-width: 0; height: 24px; display: flex; flex-direction: row; align-items: center; justify-content: flex-start; gap: 3px; padding: 0 12px; background: var(--panel); font: 12px/1 var(--f-ui); overflow: hidden; }
.pinned .pmon .nm { font-weight: 600; margin-right: 8px; } .pinned .pmon .nm.off { color: var(--dim); }
.pinned .pmon .lvb { position: relative; right: auto; top: auto; flex: none; margin: 0 8px 0 1px; }
.pinned.low .pmon .word { height: 18px; } .pinned .pmon .sp { width: 8px; flex: none; }
</style>`);

const PB0 = () => ({ hide: {} });
const PB = PB0();
// The docs' windows take this part without 49 and 58: without Ref and Phones.
const pbSwitches = [['dim', 'Dim', 'Dim by 20 dB'], ['mono', 'Mono', 'Hear it in mono'], ['swap', 'Swap', 'Swap left and right']];
const pbLevel = id => levelHTML({ id, vol: (id === 'master' ? S.masterVol : S.monVol) ?? 0, fmt: 'stereo' }).replace('data-drag="hvol"', `data-pb="${id}"`).replace('track.set_gain', id === 'master' ? 'master.set_gain' : 'monitor.set_level');
const pbValue = id => `<span class="pv" data-pv="${id}">${dbText((id === 'master' ? S.masterVol : S.monVol) ?? 0)} dB</span>`; // beside the fx, or in the place of the monitor's name
const pbMute = () => { const on = (S.monitor || {}).mute; return `<button class="tl m ${on ? 'on' : ''}" data-act="monword" data-v="mute" ${tip('Mute what you hear, not the render', '', 'monitor.toggle_mute')}>M</button>`; };
const pbMaster = () => PB.hide.master ? '<div class="hdr nh one" data-pbz="1"></div>'
  : `<div class="hdr nh one" data-pbz="master"><div class="hl"><span class="nm">Master</span>${pbValue('master')}<span class="tfxg"><button class="tq" data-act="toast" data-v="Opens the master’s fx chain" ${tip('fx of the master', '', 'fx.open_chain')}>${ic('hfx0')}</button></span></div>${pbLevel('master')}</div>`;
function pbLine() {
  const M = S.monitor || (S.monitor = {});
  const mon = PB.hide.monitor ? '<div class="pmon" data-pbz="1"></div>' : `<div class="pmon hdr" data-pbz="monitor"><span class="nm ${M.mute ? 'off' : ''}">Monitor</span>${pbValue('monitor')}${pbLevel('monitor')}${pbMute()}${pbSwitches.map(([k, n, t]) => `<button class="word ${M[k] ? 'on' : ''}" data-act="monword" data-v="${k}" ${tip(t, '', 'monitor.toggle_' + k)}>${n}</button>`).join('')}<span class="sp"></span>${typeof RF !== 'undefined' && RF.shown ? `<button class="word ${RF.on ? 'refon' : ''}" data-act="rfon" data-rf="1" ${rfTip()}>Ref</button>` : ''}${typeof CQ !== 'undefined' ? `<button class="word ${cqLook()}" data-act="cqwin" ${cqTip()}>Phones</button>` : ''}</div>`;
  return `<div class="pinned low"><div class="phd">${pbMaster()}</div>${mon}</div>`;
}
pinnedHTML = () => PB.hide.master && PB.hide.monitor ? '' : pbLine(); // eslint-disable-line no-func-assign
Object.assign(ACT2, { pbhide: v => { closeFloats(); PB.hide[v] = !PB.hide[v]; S.msg = PB.hide.master && PB.hide.monitor ? 'Both hidden: the track list brings them back' : ''; render(); } });
// the track list ends in their two eyes, as in the app
const trackListBeforePb = renderTrackList;
renderTrackList = () => { const h = trackListBeforePb(); // eslint-disable-line no-func-assign
  const at = h.lastIndexOf('</div>'), eye = (k, n) => `<div class="trow ${PB.hide[k] ? 'hid' : ''}"><i class="c" style="background:var(--dim)"></i><span class="name">${n}</span><button class="eye ${PB.hide[k] ? 'off' : ''}" data-act="pbhide" data-v="${k}" ${tip(PB.hide[k] ? 'Show' : 'Hide', '', 'track.toggle_hidden')}>${ic(PB.hide[k] ? 'eyeoff' : 'eye', 's14')}</button></div>`;
  return h.slice(0, at) + eye('master', 'Master') + eye('monitor', 'Monitor') + h.slice(at); };
win.addEventListener('contextmenu', e => {
  const z = e.target.closest('[data-pbz]'); if (!z || e.target.closest('[data-rf]')) return; e.preventDefault(); e.stopImmediatePropagation(); hideTip();
  const w = win.getBoundingClientRect(), k = w.width / win.offsetWidth || 1, line = (id, n) => ({ n: `${PB.hide[id] ? 'Show' : 'Hide'} ${n}`, act: 'pbhide', v: id });
  menu((e.clientX - w.left) / k, (e.clientY - w.top) / k, [line('master', 'master'), line('monitor', 'monitor')]);
}, true);
{ // both levels are dragged as a track's; a double click is 0 dB
  let d = null, last = { t: 0, id: '' };
  const put = (id, db) => { S[id === 'master' ? 'masterVol' : 'monVol'] = db; };
  win.addEventListener('pointerdown', e => { const c = e.target.closest && e.target.closest('[data-pb]'); if (!c || e.button) return; e.stopPropagation(); e.preventDefault();
    const id = c.dataset.pb, now = performance.now();
    if (last.id === id && now - last.t < 350) { last.t = 0; put(id, 0); return render(); }
    last = { t: now, id }; d = { id, x: e.clientX, w: Math.max(80, c.getBoundingClientRect().width), p: dbToPos((id === 'master' ? S.masterVol : S.monVol) ?? 0), moved: false }; }, true);
  window.addEventListener('pointermove', e => { if (!d) return; const dx = e.clientX - d.x; if (!d.moved && Math.abs(dx) < 3) return; d.moved = true;
    const db = Math.round(posToDb(clamp(d.p + dx / d.w * (e.shiftKey ? .1 : 1), 0, 1)) * 10) / 10; put(d.id, db);
    const c = win.querySelector(`[data-pb="${d.id}"]`); if (c) { c.classList.add('held'); c.style.setProperty('--gain', dbToPos(db).toFixed(3)); win.querySelector(`[data-pv="${d.id}"]`).textContent = dbText(db) + ' dB'; } });
  const done = () => { if (d && d.moved) render(); d = null; };
  window.addEventListener('pointerup', done); window.addEventListener('pointercancel', done);
}
{ const was = resetExtras; resetExtras = () => { was(); PB.hide = {}; S.masterVol = S.monVol = 0; S.monitor = {}; }; } // eslint-disable-line no-func-assign
const pbDemo = msg => { calm(); S.lower = false; RF.shown = true; AS.out = 'helix'; CQ.mixes = cqTwo(); S.msg = msg; };
Object.assign(DEMOS, {
  pinline: () => pbDemo('Master and Monitor on one line, 24 high'),
  pinstates: () => { pbDemo(cqSay()); S.monitor = { dim: true, mono: true }; AS.plugged = false; S.msg = cqSay(); },
});
