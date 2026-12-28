// The mock of the window, 53: what went wrong with a take, on the take (proposal, #takemarks). Where it clipped its
// waveform is red with a flag over it; a hole the input left is hatched; a gap in the playback is an outline. The status
// line counts them for the last recording and stays; a click opens the list, with each armed track's input and the delay
// a take is moved back by, measured or as the devices report. In the mock a recording clips, and drops out, by itself.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.win .tmk { position: absolute; z-index: 4; height: 13px; min-width: 9px; padding: 0; border-radius: 3px; cursor: pointer; }
.win .tmk.clip { background: var(--armed); } .win .tmk.input { background: repeating-linear-gradient(135deg, var(--armed) 0 2px, var(--panel) 2px 4px); box-shadow: inset 0 0 0 1px var(--armed); }
.win .tmk.play { background: var(--panel); box-shadow: inset 0 0 0 1.5px var(--armed); }
.win .tmk::after { content: ''; position: absolute; inset: -5px -6px; } .win .tmk:hover, .win .tmk.hot { filter: brightness(1.15); box-shadow: 0 0 0 2px var(--panel), 0 0 0 3.5px var(--armed); }
.tmhole { position: absolute; z-index: 3; pointer-events: none; background: repeating-linear-gradient(135deg, color-mix(in srgb, var(--armed) 45%, transparent) 0 1.5px, transparent 1.5px 5px); }
.win .pc.tmc { color: var(--armed); gap: 5px; } .tmc i.f { width: 7px; height: 10px; border-radius: 2px; background: var(--armed); }
.tmw { position: absolute; z-index: 40; right: 12px; bottom: 34px; width: 392px; max-height: 560px; overflow: auto; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); font-size: 12px; padding: 4px 0 8px; }
.tmw h6 { margin: 10px 14px 4px; font: 500 10px var(--f-ui); letter-spacing: .06em; text-transform: uppercase; color: var(--dim); display: flex; align-items: center; } .tmw h6 button { margin-left: auto; }
.win .tmw .ln { width: 100%; box-sizing: border-box; height: 28px; padding: 0 14px; display: grid; grid-template-columns: 14px 1fr auto; gap: 8px; align-items: center; text-align: left; color: var(--text); font-size: 12px; } .win .tmw button.ln:hover, .win .tmw .ln.hot { background: var(--line); }
.tmw .ln small { color: var(--dim); font-size: 11px; } .tmw .ln .mono { font-size: 11px; color: var(--dim); } .tmw .ln .bad { color: var(--armed); }
.tmw .tmk { position: static; width: 9px; height: 13px; display: block; pointer-events: none; }
</style>`);

const TMSAY = { clip: 'Clipped', input: 'The input dropped out', play: 'Playback dropped out' };
const TM = { on: false, marks: [], open: false, measured: false, live: 0, gone: '' };
const tmBar = b => { const n = Math.floor(b), q = Math.floor((b - n) * 4); return `${n + 1}.${q + 1}`; };
const tmLen = m => m.k === 'clip' ? `for ${(m.len * 1.89).toFixed(1)} s` : m.k === 'input' ? 'silence, 11 ms' : 'the take is whole';
const tmTip = m => `${TMSAY[m.k]} at ${tmBar(m.b)}, ${tmLen(m)}. Click to hear it`;

const drawLanesBeforeTm = drawLanes;
drawLanes = () => { // eslint-disable-line no-func-assign
  drawLanesBeforeTm(); win.querySelectorAll('.rowsin > .tmk, .rowsin > .tmhole').forEach(x => x.remove()); if (!TM.on) return;
  const cv = win.querySelector('#lanes'), host = win.querySelector('.rowsin'); if (!cv || !host) return;
  const x = cv.getContext('2d'), hw = parseInt(getComputedStyle(win).getPropertyValue('--hw')), W = cv.clientWidth, C = { W, bx: b => (b - S.viewStart) * PXB }, red = getComputedStyle(win).getPropertyValue('--armed');
  TM.marks.forEach((m, i) => S._rows.filter(r => r.t && r.t.id === m.tid && (r.kind === 'track' || (r.kind === 'lane' && m.lane != null && r.i === m.lane))).forEach(r => {
    const its = r.kind === 'track' ? (LANES[m.tid] ? LANES[m.tid][LANES[m.tid].length - 1].items : ITEMS[m.tid]) : LANES[m.tid][m.lane].items, it = (its || []).find(t => t.a <= m.b && t.b > m.b), at = C.bx(m.b); if (!it || at < 0 || at > W) return;
    const w = Math.max(9, m.len * PXB);
    if (m.k === 'clip') { x.save(); wave(x, C, { ...it, gain: 16 }, m.b, m.b + m.len, r.y + (r.kind === 'track' ? 17 : 4), r.y + r.h - 4, red, 1); x.restore(); }
    if (m.k === 'input') host.insertAdjacentHTML('beforeend', `<span class="tmhole" style="left:${hw + at}px;top:${r.y + 15}px;width:9px;height:${r.h - 21}px"></span>`);
    host.insertAdjacentHTML('beforeend', `<button class="tmk ${m.k} ${TM.hot === i ? 'hot' : ''}" data-act="tmgo" data-v="${i}" style="left:${hw + at}px;top:${r.y + 2}px;width:${w}px" ${tip(tmTip(m))}></button>`);
  }));
};

const statusPieceBeforeTm = statusPiece;
statusPiece = id => { // eslint-disable-line no-func-assign
  if (!TM.on || id !== 'dropouts') return statusPieceBeforeTm(id);
  const n = S.recording ? TM.live : TM.marks.length; if (!n) return `<button class="pc" data-act="tmopen" ${tip('The last recording: its level, its delay, and each armed input')}>${ic('rec', 's12')}</button>`;
  return `<button class="pc tmc" data-act="tmopen" ${tip(S.recording ? 'This recording has trouble: click for where' : 'The last recording had trouble: click for where')}><i class="f"></i>${n}</button>`;
};

function tmCard() {
  const arm = T.filter(t => t.arm && t.kind === 'audio');
  return `<h6>Armed</h6>${arm.map((t, i) => `<div class="ln"><span class="dot" style="background:${TM.gone && i ? 'var(--armed)' : `var(--t${t.c})`}"></span><span>${esc(t.name)} <small>input ${i + 1} · Helix</small></span>${TM.gone && i ? '<small class="bad">not connected</small>' : `<span class="mono">${i ? '−9.2 dB' : TM.marks.some(m => m.tid === t.id && m.k === 'clip') ? '<span class="bad">clipped</span>' : '−6.1 dB'}</span>`}</div>`).join('')}
    <h6>A take is moved back by</h6><div class="ln"><span></span><span><b style="font-weight:500">${TM.measured ? '12.6 ms' : '12.0 ms'}</b> <small>${TM.measured ? 'measured · the devices report 12.0' : 'as the devices report, not measured'}</small></span>${sbt(TM.measured ? 'Measure again' : 'Measure', false, 'tmmeasure')}</div>
    <h6>The last recording${TM.marks.length ? sbt('Clear the marks', false, 'tmclear') : ''}</h6>${TM.marks.length ? TM.marks.map((m, i) => `<button class="ln ${TM.hot === i ? 'hot' : ''}" data-act="tmgo" data-v="${i}"><span class="tmk ${m.k}"></span><span>${TMSAY[m.k]} <small>${esc(m.k === 'clip' ? byId(m.tid).name + ', ' : '')}${tmLen(m)}</small></span><span class="mono">${tmBar(m.b)}</span></button>`).join('') : '<div class="ln"><span></span><small>Nothing went wrong</small></div>'}`;
}
const drawOverlaysBeforeTm = drawOverlays;
drawOverlays = () => { drawOverlaysBeforeTm(); if (!TM.on || !TM.open) return; const d = document.createElement('div'); d.className = 'tmw'; d.innerHTML = tmCard(); win.appendChild(d); }; // eslint-disable-line no-func-assign

Object.assign(ACT2, {
  tmopen: () => { TM.open = !TM.open; render(); },
  tmgo: v => { const m = TM.marks[+v]; TM.hot = +v; S.pos = Math.max(0, m.b - 1); S.playFrom = S.pos; S.playing = true; S.msg = `${TMSAY[m.k]} at ${tmBar(m.b)}: plays from a bar before`; render(); },
  tmmeasure: () => { TM.measured = true; S.msg = 'Round trip 12.6 ms: takes are placed with it from now on'; render(); },
  tmclear: () => { TM.marks = []; TM.hot = null; S.msg = 'The marks are gone; ⌘Z brings them back'; render(); },
});
window.addEventListener('pointerdown', e => { if (TM.on && TM.open && win.contains(e.target) && !e.target.closest('.tmw, .tmc, .tmk')) { TM.open = false; win.querySelector('.tmw')?.remove(); } }, true);

// a recording made in the mock clips on the first armed track and drops out once
const extraTickBeforeTm = extraTick;
extraTick = dt => { extraTickBeforeTm(dt); if (!TM.on || !S.recording || S.recFrom == null) return; const n = [1.2, 2.6].filter(x => S.recTo - S.recFrom > x).length; if (n !== TM.live) { TM.live = n; render(); } }; // eslint-disable-line no-func-assign
const finishRecordingBeforeTm = finishRecording;
finishRecording = () => { // eslint-disable-line no-func-assign
  const a = S.recFrom, b = S.recTo; finishRecordingBeforeTm(); if (!TM.on || a == null || b - a < .5) return;
  const t = T.find(q => q.arm && q.kind === 'audio'), lane = LANES[t.id].length - 1; TM.live = 0; TM.hot = null;
  TM.marks = [{ tid: t.id, lane, b: a + 1.2, len: .3, k: 'clip' }, { tid: t.id, lane, b: a + 2.6, len: .02, k: 'input' }].filter(m => m.b < b);
  S.msg = TM.marks.length ? `${TM.marks.map(m => `${TMSAY[m.k].toLowerCase()} at bar ${Math.floor(m.b) + 1}`).join(' · ')} · round trip ${TM.measured ? '12.6 ms, measured' : '12.0 ms, as the devices report'}` : S.msg; render();
};
const resetExtrasBeforeTkm = resetExtras;
resetExtras = () => { resetExtrasBeforeTkm(); Object.assign(TM, { on: false, marks: [], open: false, measured: false, live: 0, gone: '', hot: null }); }; // eslint-disable-line no-func-assign
const tmDemo = (o, msg) => { calm(); S.lower = false; S.loop = false; S.pos = 18; Object.assign(TM, { on: true }, o); S.msg = msg; };
const TMSET = () => [{ tid: 'gl', b: 5.25, len: .5, k: 'clip' }, { tid: 'gl', b: 9.5, len: .25, k: 'clip' }, { tid: 'gl', b: 12, len: .02, k: 'input' }, { tid: 'gl', b: 15.5, len: .02, k: 'play' }];
Object.assign(DEMOS, {
  takemarks: () => tmDemo({ marks: TMSET() }, 'Clipped twice, first at bar 6 · the input dropped out at bar 13 · playback dropped out at bar 16'),
  takemarkslist: () => tmDemo({ marks: TMSET(), open: true }, 'Click a line to hear it from a bar before'),
  takemarksrec: () => { tmDemo({}, ''); S.pos = 18; S.playFrom = 18; S.recording = true; S.playing = true; },
  takemarksclean: () => tmDemo({ open: true, measured: true }, 'Peak −6.1 dB · round trip 12.6 ms, measured'),
});
