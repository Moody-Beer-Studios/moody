// The mock of the window, 63: the Master and the Monitor as low as they go (proposal, #pinned). One line of 24 for both:
// the master in the headers' columns, the monitor beside it, on the lanes' side that was empty, with its switches as words.
// The other way is two rows of 24, where the monitor's switches are icons to fit the headers' width.
'use strict';

Object.assign(IC, {
  pdim: '<path d="M2.5 6h2.5L8.5 3v10L5 10H2.5z"/><path d="M11 8h3.5"/>',
  pmono: '<circle cx="6" cy="8" r="4"/><circle cx="10" cy="8" r="4"/>',
  pswap: '<path d="M2 5h11.5M11 2.6 13.5 5 11 7.4M14 11H2.5M5 8.6 2.5 11 5 13.4"/>',
  pref: '<circle cx="8" cy="8" r="6"/><circle cx="8" cy="8" r="2"/>',
});
document.head.insertAdjacentHTML('beforeend', `<style>
.pinned.low { z-index: 4; } .pinned.low .hdr { height: 24px; border-bottom: 0; } .pinned.low .hdr + .hdr { border-top: 1px solid var(--line); height: 25px; }
.pinned.low .lvb { touch-action: none; }
.pinned.low .hdr .tfxg { margin-left: 2px; }
.pinned .pmon { position: relative; flex: 1; min-width: 0; height: 24px; display: flex; flex-direction: row; align-items: center; justify-content: flex-start; gap: 3px; padding: 0 12px; background: var(--panel); font: 12px/1 var(--f-ui); overflow: hidden; }
.pinned .pmon .nm { font-weight: 600; margin-right: 8px; } .pinned .pmon .nm.off { color: var(--dim); }
.pinned .pmon .lvb { position: relative; right: auto; top: auto; flex: none; margin: 0 8px 0 1px; }
.pinned.low .pmon .word { height: 18px; } .pinned .pmon .sp { width: 8px; flex: none; }
.pinned.low .hdr .nm { padding-right: 2px; } .pinned.low .hl:has(.pi) { gap: 2px; } .pinned.low .tq.pi { min-width: 20px; width: 20px; padding: 0; height: 18px; color: var(--dim); }
.pinned.low .tq.pi.on { color: var(--accent); background: color-mix(in srgb, var(--accent) 18%, transparent); }
.pinned.low .tq.pi.refon { background: var(--ref); color: #fff; } .pinned.low .tq.pi.cqgone { color: var(--armed); box-shadow: inset 0 0 0 1px var(--armed); } .pinned.low .tq.pi.cqhear { background: var(--accent); color: var(--bg); }
</style>`);

const PB0 = () => ({ as: null, hide: {} });
const PB = PB0(); // as: 'line' or 'rows', only on its own card while it is a proposal
const pbSwitches = [['dim', 'Dim', 'Dim by 20 dB'], ['mono', 'Mono', 'Hear it in mono'], ['swap', 'Swap', 'Swap left and right']];
const pbLevel = id => levelHTML({ id, vol: (id === 'master' ? S.masterVol : S.monVol) ?? 0, fmt: 'stereo' }).replace('data-drag="hvol"', `data-pb="${id}"`).replace('track.set_gain', id === 'master' ? 'master.set_gain' : 'monitor.set_level');
const pbMute = () => { const on = (S.monitor || {}).mute; return `<button class="tl m ${on ? 'on' : ''}" data-act="monword" data-v="mute" ${tip('Mute what you hear, not the render', '', 'monitor.toggle_mute')}>M</button>`; };
const pbMaster = () => PB.hide.master ? '<div class="hdr nh one" data-pbz="1"></div>'
  : `<div class="hdr nh one" data-pbz="master"><div class="hl"><span class="nm">Master</span><span class="tfxg"><button class="tq" data-act="toast" data-v="Opens the master’s fx chain" ${tip('fx of the master', '', 'fx.open_chain')}>${ic('hfx0')}</button></span></div>${pbLevel('master')}</div>`;
function pbLine() {
  const M = S.monitor || (S.monitor = {});
  const mon = PB.hide.monitor ? '<div class="pmon" data-pbz="1"></div>' : `<div class="pmon hdr" data-pbz="monitor"><span class="nm ${M.mute ? 'off' : ''}">Monitor</span>${pbLevel('monitor')}${pbMute()}${pbSwitches.map(([k, n, t]) => `<button class="word ${M[k] ? 'on' : ''}" data-act="monword" data-v="${k}" ${tip(t, '', 'monitor.toggle_' + k)}>${n}</button>`).join('')}<span class="sp"></span><button class="word ${RF.on ? 'refon' : ''}" data-act="rfon" data-rf="1" ${rfTip()}>Ref</button><button class="word ${cqLook()}" data-act="cqwin" ${cqTip()}>Phones</button></div>`;
  return `<div class="pinned low"><div class="phd">${pbMaster()}</div>${mon}</div>`;
}
function pbRows() {
  const M = S.monitor || (S.monitor = {}), b = (cls, act, icon, t) => `<button class="tq pi ${cls}" ${act} ${t}>${ic(icon)}</button>`;
  const mon = `<div class="hdr nh one" data-pbz="monitor"><div class="hl"><span class="nm">Monitor</span>${b(RF.on ? 'refon' : '', 'data-act="rfon" data-rf="1"', 'pref', rfTip())}${b(cqLook(), 'data-act="cqwin"', 'hmon', cqTip())}${pbSwitches.map(([k, n, t]) => b(M[k] ? 'on' : '', `data-act="monword" data-v="${k}"`, 'p' + k, tip(t, '', 'monitor.toggle_' + k))).join('')}${pbMute()}</div>${pbLevel('monitor')}</div>`;
  return `<div class="pinned low"><div class="phd">${PB.hide.master ? '' : pbMaster()}${PB.hide.monitor ? '' : mon}</div></div>`;
}
const pinnedBeforePb = pinnedHTML;
pinnedHTML = () => !PB.as ? pinnedBeforePb() : PB.hide.master && PB.hide.monitor ? '' : PB.as === 'line' ? pbLine() : pbRows(); // eslint-disable-line no-func-assign
Object.assign(ACT2, { pbhide: v => { closeFloats(); PB.hide[v] = !PB.hide[v]; S.msg = PB.hide.master && PB.hide.monitor ? 'Both hidden: the track list brings them back' : ''; render(); } });
// the track list ends in their two eyes, as in the app
const trackListBeforePb = renderTrackList;
renderTrackList = () => { const h = trackListBeforePb(); if (!PB.as) return h; // eslint-disable-line no-func-assign
  const at = h.lastIndexOf('</div>'), eye = (k, n) => `<div class="trow ${PB.hide[k] ? 'hid' : ''}"><i class="c" style="background:var(--dim)"></i><span class="name">${n}</span><button class="eye ${PB.hide[k] ? 'off' : ''}" data-act="pbhide" data-v="${k}" ${tip(PB.hide[k] ? 'Show' : 'Hide', '', 'track.toggle_hidden')}>${ic(PB.hide[k] ? 'eyeoff' : 'eye', 's14')}</button></div>`;
  return h.slice(0, at) + eye('master', 'Master') + eye('monitor', 'Monitor') + h.slice(at); };
win.addEventListener('contextmenu', e => {
  const z = PB.as && e.target.closest('[data-pbz]'); if (!z || e.target.closest('[data-rf]')) return; e.preventDefault(); e.stopImmediatePropagation(); hideTip();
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
    const c = win.querySelector(`[data-pb="${d.id}"]`); if (c) { c.classList.add('held'); c.style.setProperty('--gain', dbToPos(db).toFixed(3)); c.querySelector('b').textContent = dbText(db); } });
  const done = () => { if (d && d.moved) render(); d = null; };
  window.addEventListener('pointerup', done); window.addEventListener('pointercancel', done);
}
{ const was = resetExtras; resetExtras = () => { was(); Object.assign(PB, PB0()); S.masterVol = S.monVol = 0; S.monitor = {}; }; } // eslint-disable-line no-func-assign
const pbDemo = (as, msg) => { calm(); S.lower = false; RF.shown = true; AS.out = 'helix'; CQ.mixes = cqTwo(); PB.as = as; S.msg = msg; };
Object.assign(DEMOS, {
  pinline: () => pbDemo('line', 'Master and Monitor on one line, 24 high'),
  pinrows: () => pbDemo('rows', 'Master and Monitor as two rows of 24'),
  pinstates: () => { pbDemo('line', cqSay()); S.monitor = { dim: true, mono: true }; AS.plugged = false; S.msg = cqSay(); },
  pinnow: () => pbDemo(null, 'As it is today, with Ref added: two rows of 48'),
});
