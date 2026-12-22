// The mock of the window, 39: an input that is not there (proposal, #inputs). A track records from an input by its number,
// and the device that is open may not have that many, or not be connected at all; a MIDI keyboard may be unplugged. An
// armed track then loses its solid red: its R is an outline with a stroke through it, and its input a dashed chip, the
// arrow short of the plug. One that is not armed has a faint R. The status line says which and why, and R in the top bar is dim. A click on
// the chip lists what there is, and the connected device that has the input. The status line's input changes the device,
// so that it can be tried: unplug the Helix and plug it in again.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.hdr .tl.r.away { color: var(--faint); opacity: .55; }
.hdr .tl.r.on.away { opacity: 1; color: var(--dim); box-shadow: inset 0 0 0 1.5px var(--armed);
  background: linear-gradient(to top right, transparent calc(50% - .8px), var(--armed) calc(50% - .8px), var(--armed) calc(50% + .8px), transparent calc(50% + .8px)), var(--hbtn); }
.hdr .tl.r.on.away:hover { outline: none; }
.hdr .tin.away { background: none; border: 1px dashed var(--armed); padding: 0 4px 0 2px; }
.hdr .tq.mon.away { opacity: .45; }
.topbar .b.away { opacity: .4; }
.menu .mi .no { color: var(--armed); } .menu .mi .no s { text-decoration-thickness: 1.5px; } .menu .mi .k.why { font-family: var(--f-ui); }
@keyframes iaflash { 50% { box-shadow: 0 0 0 3px var(--armed); } }
.iaflash { animation: iaflash .22s 2; }
</style>`);

IC.hinputno = '<path d="M1.5 8H5M3.4 6 5.4 8l-2 2"/><path d="M11.5 3.5v9"/><circle cx="11.5" cy="8" r="2.6"/>';
const IA_DEV = { helix: { n: 'Helix', in: 8 }, mic: { n: 'MacBook Pro Microphone', in: 1 } };
const IA = { on: false, chosen: 'helix', plugged: true, keys: true, was: null }; // on: only while its states show
const iaDev = () => IA.chosen === 'helix' && !IA.plugged ? null : IA_DEV[IA.chosen];
const iaCount = n => `${n} input${n === 1 ? '' : 's'}`;
const iaNum = t => +(/^in (\d+)/.exec(t.input || '') || [])[1] || 0;
// why a track's input is not there, or nothing
function iaWhy(t) {
  if (!IA.on || !t.input || t.kind === 'folder' || t.kind === 'click') return '';
  if (!iaNum(t)) return t.input === 'Keystation' && !IA.keys ? 'Keystation is not connected' : '';
  const d = iaDev(), n = iaNum(t);
  return !d ? `${IA_DEV[IA.chosen].n} is not connected` : n > d.in ? `${d.n} has ${iaCount(d.in)}, not input ${n}` : '';
}
const iaStuck = () => T.filter(t => t.arm && isShown(t) && iaWhy(t));
// the status line's words: what is missing first, because the line may be cut at its end
function iaSays() {
  const xs = iaStuck(), d = iaDev(); if (!xs.length) return '';
  const who = xs.length > 1 ? `${xs.length} armed tracks` : `“${xs[0].name}”`, ns = [...new Set(xs.map(iaNum).filter(n => n))];
  if (d && ns.length && xs.every(iaNum)) return `No input ${ns.join(', ')} for ${who}: ${d.n} has ${d.in}`;
  return `${[...new Set(xs.map(t => iaNum(t) ? IA_DEV[IA.chosen].n : t.input))].join(' and ')} not connected: ${who} cannot record`;
}

const headerHTMLBeforeIa = headerHTML;
headerHTML = (t, h, top, preview) => { // eslint-disable-line no-func-assign
  const html = headerHTMLBeforeIa(t, h, top, preview), why = iaWhy(t); if (!why) return html;
  const d = document.createElement('div'); d.innerHTML = html;
  const r = d.querySelector('.tl.r'), chip = d.querySelector('.tin'), mon = d.querySelector('.tq.mon'), io = d.querySelector('.tq.io');
  const says = t.arm ? `Armed, but nothing would be recorded: ${why}` : `Nothing to record from: ${why}`;
  if (r) { r.classList.add('away'); r.dataset.tip = `${says}||track.toggle_arm`; }
  if (io) io.classList.remove('live');
  if (t.arm) d.querySelectorAll('.rail i, .rail u').forEach(m => m.remove()); // nothing comes in
  if (mon) mon.classList.add('away');
  if (chip) { chip.classList.add('away'); chip.querySelector('svg').outerHTML = ic('hinputno'); chip.dataset.tip = `${why} — click to pick another||track.set_input`; }
  return d.innerHTML;
};

// The menu of inputs: what the open device has, then the one the track has and cannot reach, then a device that has it
function iaMenu(tid, el) {
  const t = byId(tid), d = iaDev(), why = iaWhy(t), n = iaNum(t), wr = win.getBoundingClientRect(), r = el.getBoundingClientRect(), sc = wr.width / win.offsetWidth || 1;
  const here = on => on ? '✓' : '', rows = [];
  if (n) {
    rows.push({ h: d ? `${d.n} · ${iaCount(d.in)}` : `${IA_DEV[IA.chosen].n} · not connected` });
    if (why) rows.push({ n: `<span class="no"><s>Input ${n}</s></span>`, k: d ? 'not on this device ✓' : 'waiting for it ✓', act: 'iakeep', t: tid });
    for (let i = 1; d && i <= d.in; i++) rows.push({ n: `Input ${i}`, k: here(i === n), act: 'iagive', v: `in ${i}`, t: tid });
    rows.push('-');
    Object.entries(IA_DEV).forEach(([k, x]) => { if (why && k !== IA.chosen && x.in >= n && (k !== 'helix' || IA.plugged)) rows.push({ n: `Record from ${x.n}`, k: iaCount(x.in), act: 'iadev', v: k }); });
  } else {
    rows.push({ h: 'MIDI' }, { n: 'Every keyboard', k: here(t.input === 'MIDI'), act: 'iagive', v: 'MIDI', t: tid });
    rows.push(IA.keys ? { n: 'Keystation', k: here(t.input === 'Keystation'), act: 'iagive', v: 'Keystation', t: tid } : { n: '<span class="no"><s>Keystation</s></span>', k: 'not connected ✓', act: 'iakeep', t: tid });
    rows.push('-');
  }
  rows.push({ n: n ? 'Input device…' : 'MIDI settings…', act: 'place', v: n ? 'Audio' : 'MIDI' });
  menu((r.left - wr.left) / sc, (r.bottom - wr.top) / sc + 3, rows);
}

const renderStatusBeforeIa = renderStatus;
renderStatus = () => { // eslint-disable-line no-func-assign
  const html = renderStatusBeforeIa(); if (!IA.on) return html;
  const d = document.createElement('div'), says = S.recording ? '' : iaSays(), dev = iaDev(); d.innerHTML = html;
  const msg = d.querySelector('.msg'); if (says && msg) { msg.className = 'msg notice'; msg.textContent = says; }
  const lvl = d.querySelector('#inlvl'), pc = lvl && lvl.closest('.pc');
  if (pc) { pc.dataset.act = 'iadevs'; pc.dataset.tip = 'Input device — click to change it, or to pull its cable here||audio.choose_input';
    [...pc.childNodes].filter(c => c.nodeType === 3).forEach(c => { c.textContent = dev ? `${dev.n} · ${dev.in} in` : `${IA_DEV[IA.chosen].n}: not connected`; }); }
  return d.innerHTML;
};
const renderTopBeforeIa = renderTop;
renderTop = () => { // eslint-disable-line no-func-assign
  const html = renderTopBeforeIa(); if (!IA.on || S.recording || !iaStuck().length) return html;
  const d = document.createElement('div'); d.innerHTML = html;
  d.querySelectorAll('[data-act="record"]').forEach(b => { b.classList.add('away'); b.dataset.tip = `${iaSays()}|R|transport.record`; });
  return d.innerHTML;
};

// R does not start while an armed track could not record: it points at the tracks
function iaRefuse() {
  if (!IA.on || S.recording || !iaStuck().length) return false;
  render();
  iaStuck().forEach(t => win.querySelectorAll(`.hdr[data-t="${t.id}"] .away`).forEach(b => b.classList.add('iaflash')));
  return true;
}
win.addEventListener('keydown', e => {
  if (e.key.toLowerCase() !== 'r' || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.target.closest('input')) return;
  if (iaRefuse()) { e.preventDefault(); e.stopImmediatePropagation(); }
}, true);
{
  const actWas = act;
  act = (a, el, e) => a === 'record' && iaRefuse() ? undefined : actWas(a, el, e); // eslint-disable-line no-func-assign
}
// a header's R switches in place: its sign, the status line and the top bar follow when the button is let go
window.addEventListener('pointerup', () => { if (IA.on && drag && drag.kind === 'swipe' && drag.key === 'arm') setTimeout(render); }, true);

const iopopBeforeIa = ACT2.iopop;
Object.assign(ACT2, {
  iopop: (v, tid, el, e) => { const chip = IA.on && el.closest('.tin'); return chip ? iaMenu(tid, chip) : iopopBeforeIa ? iopopBeforeIa(v, tid, el, e) : ioPop(tid, el); },
  iagive: (v, tid) => { closeFloats(); byId(tid).input = v; S.msg = `Input of ${byId(tid).name}: ${v}`; render(); },
  iakeep: () => closeFloats(),
  iadev: v => { closeFloats(); IA.chosen = v; const d = iaDev(); S.msg = d ? `Recording from ${d.n}, ${iaCount(d.in)}` : ''; render(); },
  iadevs: (v, tid, el) => { const wr = win.getBoundingClientRect(), r = el.getBoundingClientRect(), sc = wr.width / win.offsetWidth || 1;
    menu((r.left - wr.left) / sc, (r.top - wr.top) / sc - 170, [{ h: 'Input device' },
      ...Object.entries(IA_DEV).map(([k, x]) => ({ n: x.n, k: `${k === 'helix' && !IA.plugged ? 'not connected' : iaCount(x.in)}${k === IA.chosen ? ' ✓' : ''}`, act: 'iadev', v: k })), '-', { h: 'To try it here' },
      { n: IA.plugged ? 'Unplug the Helix' : 'Plug the Helix in', act: 'iaplug' }, { n: IA.keys ? 'Unplug the Keystation' : 'Plug the Keystation in', act: 'iakeys' }]); },
  iaplug: () => { closeFloats(); IA.plugged = !IA.plugged; S.msg = IA.plugged ? 'Helix is back' : ''; render(); },
  iakeys: () => { closeFloats(); IA.keys = !IA.keys; S.msg = IA.keys ? 'Keystation is back' : ''; render(); },
});

const resetExtrasIa = resetExtras;
resetExtras = () => { resetExtrasIa(); if (IA.was) IA.was.forEach(([id, input, arm]) => Object.assign(byId(id), { input, arm })); Object.assign(IA, { on: false, chosen: 'helix', plugged: true, keys: true, was: null }); }; // eslint-disable-line no-func-assign
function iaOpen(chosen, plugged, keys) {
  calm(); S.playing = false; S.recording = false; S.lower = false; IA.was = T.map(t => [t.id, t.input, t.arm]);
  Object.assign(IA, { on: true, chosen, plugged, keys });
  Object.assign(byId('gl'), { input: 'in 5', arm: true }); Object.assign(byId('gr'), { input: 'in 1', arm: true }); byId('drums').input = 'Keystation';
  S.sel = new Set(['gl']); S.pos = 8;
}
Object.assign(DEMOS, {
  inputs: () => iaOpen('mic', true, true),
  inputsmenu: () => { iaOpen('mic', true, true); setTimeout(() => { const c = win.querySelector('.hdr[data-t="gl"] .tin'); if (c) iaMenu('gl', c); }, 30); },
  inputsgone: () => { iaOpen('helix', false, false); byId('drums').arm = true; },
  inputslow: () => { iaOpen('mic', true, true); S.hpreset = 'compact'; S.header = buckets(HPRESET.compact); },
});
