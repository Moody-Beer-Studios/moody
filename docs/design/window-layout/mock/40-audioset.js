// The mock of the window, 40: Settings › Audio, laid out again (proposal, #audioset). The device chosen and what it does now
// are one row: which one *System default* is, its rate, a meter for each input. A buffer size says what it costs and what it
// brings: the delay from playing to hearing, the load, the dropouts. The round trip says whether it was measured or is what
// the devices report. An action's name shows on the row under the pointer only. Devices can be changed and unplugged here.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.asw .srow { grid-template-columns: minmax(0, 1fr) 372px; padding: 7px 0; gap: 20px; border-top: 0; }
.asw .sgrp { height: 30px; border-bottom: 1px solid var(--line); margin-bottom: 3px; }
.asw .srow small { font-size: 11px; line-height: 1.35; margin-top: 2px; color: var(--dim); }
.asw .srow small.bad, .asw .bad { color: var(--armed); font-weight: 400; }
.asw .srow > div:last-child { gap: 6px; justify-content: flex-end; }
.asw .srow.top { align-items: start; } .asw .srow.top > div:first-child { padding-top: 5px; }
.asw .aid { font: 10px var(--f-mono); color: var(--faint); margin-left: 8px; visibility: hidden; } .asw .srow:hover .aid { visibility: visible; }
.win .asw .pick { width: 372px; height: 28px; box-sizing: border-box; padding: 0 10px; border-radius: 5px; background: var(--groove); box-shadow: inset 0 0 0 1px var(--line); display: flex; align-items: center; gap: 8px; color: var(--text); font-size: 12px; }
.win .asw .pick:hover { box-shadow: inset 0 0 0 1px var(--hedge); } .win .asw .pick.short { width: 180px; }
.asw .pick .how { color: var(--faint); font-size: 11px; margin-left: auto; } .asw .pick .car { color: var(--dim); font-size: 9px; margin-left: auto; } .asw .pick .how + .car { margin-left: 0; }
.asw .chs { width: 100%; display: grid; grid-template-columns: repeat(var(--n), 1fr); gap: 5px 12px; }
.asw .ch { display: grid; grid-template-columns: 11px 1fr; align-items: center; gap: 5px; font: 10px var(--f-mono); color: var(--faint); height: 14px; }
.asw .ch.one { grid-template-columns: 11px 1fr 46px; } .asw .ch b { font-weight: 400; text-align: right; color: var(--dim); }
.asw .bar { height: 5px; border-radius: 3px; background: var(--groove); box-shadow: inset 0 0 0 1px var(--line); overflow: hidden; display: block; } .asw .bar i { display: block; height: 100%; width: 0; background: var(--meter); border-radius: 3px; }
.asw .ch.live { color: var(--text); }
.asw .under { width: 100%; display: flex; align-items: center; gap: 12px; min-height: 24px; } .asw .under .chs { flex: 1; width: auto; } .asw .under .idle { flex: 1; font-size: 11px; color: var(--dim); }
.asw .big { font: 13px var(--f-ui); font-variant-numeric: tabular-nums; } .asw .aside { color: var(--dim); font-size: 11px; }
.asw .load { width: 120px; } .asw .load.hot i { background: var(--armed); }
.asw .bufs { display: flex; gap: 3px; width: 100%; } .win .asw .bufs .sbt { flex: 1; justify-content: center; padding: 0 4px; }
</style>`);

const AS_OUT = { mac: { n: 'MacBook Pro Speakers', ch: 2, ms: 5.1 }, helix: { n: 'Helix', ch: 8, ms: 2.1 }, phones: { n: 'External Headphones', ch: 2, ms: 2.0 } };
const AS_IN = { mac: { n: 'MacBook Pro Microphone', ch: 1, ms: 30 }, helix: { n: 'Helix', ch: 8, ms: 2.3 } };
const AS_BUFS = [64, 128, 256, 512, 1024], AS_AHEAD = ['Off', '50 ms', '100 ms', '200 ms'];
const AS0 = () => ({ out: '', in: '', buf: 0, rate: 0, plugged: true, listen: true, drops: 0, heavy: false, measured: { 'mac/mac': 35.7 }, busy: 0, test: 0, ahead: 3, ring: 0, lv: [] });
const AS = AS0();
const asThere = k => k !== 'helix' || AS.plugged;
const asOut = () => AS.out && asThere(AS.out) ? AS.out : 'mac', asIn = () => AS.in ? (asThere(AS.in) ? AS.in : '') : 'mac';
const asRate = () => AS.rate || 48, asBuf = () => AS.buf || 512, asPair = () => `${asIn()}/${asOut()}`;
const asSays = () => AS_IN[asIn()].ms + AS_OUT[asOut()].ms;
const asTrip = () => AS.measured[asPair()] || asSays();
const asLoad = () => Math.min(97, Math.round((AS.heavy ? 6 : 2) + (AS.heavy ? 5200 : 500) / asBuf() * asRate() / 48));
const asMs = v => v < 10 ? v.toFixed(1) : Math.round(v);
const asId = id => `<span class="aid">${id}</span>`;
const asPick = (act, n, how, cls = '', bad = false) => `<button class="pick ${cls}" data-act="${act}"><span>${esc(n)}</span>${how ? `<span class="how ${bad ? 'bad' : ''}">${how}</span>` : ''}<span class="car">▼</span></button>`;
const asChans = (n, side) => `<div class="chs" style="--n:${Math.min(n, 4)}">${Array.from({ length: n }, (_, i) => `<div class="ch ${n === 1 ? 'one' : ''}" data-as="${side}${i}">${i + 1}<span class="bar"><i></i></span>${n === 1 ? '<b></b>' : ''}</div>`).join('')}</div>`;
const asRow = (n, id, doc, ctl, cls = '', bad = false) => `<div class="srow ${cls}"><div>${n}${id ? asId(id) : ''}${doc ? `<small class="${bad ? 'bad' : ''}">${doc}</small>` : ''}</div><div>${ctl}</div></div>`;

function asMain() {
  const o = AS_OUT[asOut()], i = asIn() && AS_IN[asIn()], lostO = AS.out && !asThere(AS.out), lostI = AS.in && !asThere(AS.in);
  const count = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`, load = asLoad(), next = AS_BUFS[AS_BUFS.indexOf(asBuf()) + 1];
  const how = (k, lost) => lost ? 'not connected' : k ? '' : 'system default';
  const outCtl = asPick('asout', AS.out ? AS_OUT[AS.out].n : o.n, how(AS.out, lostO), '', lostO)
    + `<div class="under">${asChans(o.ch, 'o')}${sbt(AS.test ? 'Playing…' : 'Test sound', !!AS.test, 'astest', '', tip('A soft tone on each output in turn'))}</div>`;
  const inCtl = asPick('asin', AS.in ? AS_IN[AS.in].n : i.n, how(AS.in, lostI), '', lostI)
    + (i ? `<div class="under">${AS.listen ? asChans(i.ch, 'i') : `<span class="idle">Closed until a track is armed</span>${sbt('Check the levels', false, 'aslisten')}`}</div>` : '');
  const bufs = `<div class="bufs">${sbt('Own · 512', !AS.buf, 'asbuf', '0', tip('The device’s own size, as the system has it set: 512'))}${AS_BUFS.map(b => sbt(b, AS.buf === b, 'asbuf', b, tip(`${b} frames: ${(b / asRate()).toFixed(1)} ms`))).join('')}</div>`;
  const got = AS.measured[asPair()];
  const trip = !i ? '<span class="aside">needs an input</span>' : AS.busy ? '<span class="aside">Listening for the noise…</span>'
    : `<span class="aside">${got ? `measured · the devices report ${asSays().toFixed(1)}` : 'as the devices report'}</span><span class="big">${asTrip().toFixed(1)} ms</span>${sbt(got ? 'Measure again' : 'Measure', false, 'asmeasure', '', tip('Plays bursts of noise: needs a cable from an output to the input, or a microphone near the speakers', '⇧⌘L', 'audio.measure_latency'))}`;
  return `<div class="asw">
    <div class="sgrp">Devices</div>
    ${asRow('Output', 'audio.choose_output', lostO ? `Playing on ${o.n} until it is back` : `${asRate()} kHz · ${count(o.ch, 'output')}`, outCtl, 'top', lostO)}
    ${asRow('Input', 'audio.choose_input', lostI ? 'Nothing can be recorded until it is back' : `${asRate()} kHz · ${count(i.ch, 'input')}`, inCtl, 'top', lostI)}
    ${asRow('Sample rate', 'audio.set_rate', '', asPick('asrate', `${asRate()} kHz`, AS.rate ? '' : 'device’s own'))}
    <div class="sgrp">Delay and dropouts</div>
    ${asRow('Buffer size', 'audio.set_buffer', 'Smaller: you hear yourself sooner. Larger: fewer dropouts', bufs)}
    ${asRow('From playing to hearing it', '', 'Through Moody, on a track that is monitored', i ? `<span class="big">about ${asMs(asTrip() + 2 * asBuf() / asRate())} ms</span>` : '<span class="aside">needs an input</span>')}
    ${asRow('Load', '', AS.drops ? 'Gaps in the sound since the device was opened' : '', `<span class="aside ${AS.drops ? 'bad' : ''}">${AS.drops ? count(AS.drops, 'dropout') : 'no dropouts'}</span><span class="bar load ${load > 70 ? 'hot' : ''}"><i style="width:${load}%"></i></span><span class="big">${load}%</span>${AS.drops && next ? sbt(`Use ${next}`, false, 'asbuf', next, tip('The next larger buffer')) : ''}`)}
    <div class="sgrp">Recording and playback</div>
    ${asRow('Round trip', 'audio.measure_latency', 'A take is moved back by this, to where you played it', trip)}
    ${asRow('Render ahead', 'audio.render_ahead', 'Gives a small buffer room for a big song. Changes to effects are heard this much later', asPick('asahead', AS_AHEAD[AS.ahead], '', 'short'))}
    ${asRow('When playback stops', 'audio.when_stopped', '', ['Stop at once', 'Let effects ring out'].map((n, k) => sbt(n, k === AS.ring, 'asring', k)).join(''))}
    <div class="sgrp">MIDI</div>
    ${asRow('Inputs', '', '', '<span class="aside">Keystation 61 · HX Stomp</span>')}
  </div>`;
}
PLACES.Audio = ['Of this computer, the same in every project', []];
const drawSettingsBeforeAs = drawSettings;
drawSettings = () => { // eslint-disable-line no-func-assign
  const top = AS.top || 0; drawSettingsBeforeAs(); if (S.settings !== 'Audio') { AS.top = 0; return; }
  const m = win.querySelector('.setw .main'); m.insertAdjacentHTML('beforeend', asMain()); m.scrollTop = top;
  m.addEventListener('scroll', () => { AS.top = m.scrollTop; });
};

// the meters: a voice on the Mac's microphone, a guitar on the Helix's first two inputs, silence on the rest
function asMeters(dt) {
  const w = win.querySelector('.asw'); if (!w) return;
  AS.t = (AS.t || 0) + dt; const t = AS.t;
  const hit = asIn() === 'helix' ? Math.max(0, 1 - (t % .62) * 1.5) * .8 : .28 + .1 * Math.sin(t * 5) + .06 * Math.sin(t * 13);
  w.querySelectorAll('[data-as]').forEach(el => {
    const side = el.dataset.as[0], n = +el.dataset.as.slice(1); let v = 0;
    if (side === 'i') v = asIn() === 'helix' ? (n < 2 ? hit * (n ? .86 : 1) : 0) : hit;
    else if (AS.test) v = Math.floor((3 - AS.test) / 3 * AS_OUT[asOut()].ch) === n ? .62 : 0;
    el.classList.toggle('live', v > .02); el.querySelector('i').style.width = `${(v * 100).toFixed(1)}%`;
    const b = el.querySelector('b'); if (b && !(Math.floor(t * 6) === AS.said)) b.textContent = v > .02 ? `−${Math.round(56 * (1 - v))} dB` : '−∞ dB';
  });
  AS.said = Math.floor(t * 6);
  if (AS.test && (AS.test = Math.max(0, AS.test - dt)) === 0) render();
  if (AS.busy && (AS.busy = Math.max(0, AS.busy - dt)) === 0) { AS.measured[asPair()] = +(asSays() + .6).toFixed(1); S.msg = `Round trip ${AS.measured[asPair()].toFixed(1)} ms: takes are placed with it from now on`; render(); }
}
const extraTickBeforeAs = extraTick;
extraTick = dt => { extraTickBeforeAs(dt); asMeters(dt); }; // eslint-disable-line no-func-assign

function asMenu(el, rows) { const wr = win.getBoundingClientRect(), r = el.getBoundingClientRect(), sc = wr.width / win.offsetWidth || 1;
  menu((r.left - wr.left) / sc, (r.bottom - wr.top) / sc + 3, rows); const m = [...win.querySelectorAll('.menu')].pop(); if (m) { m.style.zIndex = 60; m.style.minWidth = `${r.width / sc - 10}px`; } }
const asDevs = (el, list, cur, act, word) => asMenu(el, [
  { n: 'System default', k: `${list.mac.n}${cur ? '' : ' ✓'}`, act, v: 'default' }, '-',
  ...Object.entries(list).map(([k, d]) => ({ n: d.n, k: `${asThere(k) ? `${d.ch} ${word}${d.ch === 1 ? '' : 's'}` : 'not connected'}${k === cur ? ' ✓' : ''}`, act, v: k })),
  '-', { h: 'To try it here' }, { n: AS.plugged ? 'Unplug the Helix' : 'Plug the Helix in', act: 'asplug' }]);
const asSet = f => { closeFloats(); f(); render(); };
Object.assign(ACT2, {
  asout: (v, t, el) => asDevs(el, AS_OUT, AS.out, 'assetout', 'output'), asin: (v, t, el) => asDevs(el, AS_IN, AS.in, 'assetin', 'input'),
  assetout: v => asSet(() => { AS.out = v === 'default' ? '' : v; AS.drops = 0; }), assetin: v => asSet(() => { AS.in = v === 'default' ? '' : v; }),
  asplug: () => asSet(() => { AS.plugged = !AS.plugged; }),
  asrate: (v, t, el) => asMenu(el, [{ n: 'The device’s own', k: `48 kHz${AS.rate ? '' : ' ✓'}`, act: 'assetrate', v: '0' }, '-', ...[44.1, 48, 88.2, 96].map(r => ({ n: `${r} kHz`, k: AS.rate === r ? '✓' : '', act: 'assetrate', v: String(r) }))]),
  assetrate: v => asSet(() => { AS.rate = +v; }),
  asahead: (v, t, el) => asMenu(el, AS_AHEAD.map((n, k) => ({ n, k: k === AS.ahead ? '✓' : '', act: 'assetahead', v: String(k) }))), assetahead: v => asSet(() => { AS.ahead = +v; }),
  asring: v => asSet(() => { AS.ring = +v; }),
  asbuf: v => asSet(() => { AS.buf = +v; AS.drops = 0; }),
  astest: () => asSet(() => { AS.test = 3; }), aslisten: () => asSet(() => { AS.listen = true; }), asmeasure: () => asSet(() => { AS.busy = 2; }),
});
const resetExtrasAs = resetExtras;
resetExtras = () => { resetExtrasAs(); Object.assign(AS, AS0(), { top: 0 }); }; // eslint-disable-line no-func-assign
const asOpen = o => { calm(); Object.assign(AS, o); S.settings = 'Audio'; };
Object.assign(DEMOS, {
  audioset: () => asOpen({}),
  audiosethelix: () => asOpen({ out: 'helix', in: 'helix', buf: 128 }),
  audiosetdrops: () => asOpen({ out: 'helix', in: 'helix', buf: 64, heavy: true, drops: 14 }),
  audiosetgone: () => asOpen({ out: 'helix', in: 'helix', buf: 128, plugged: false }),
  audiosetclosed: () => asOpen({ listen: false, measured: {} }),
});
