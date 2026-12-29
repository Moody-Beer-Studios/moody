// The mock of the window, 56: practise a section (proposal, #practice). The loop, with a bar counted in before each
// pass, slower at first and faster every few passes. A right click on the loop's button (a long press by touch) opens
// its card; ⇧L starts and stops it. Nothing in the song changes: the tempo shown is the one that plays.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.prc { position: absolute; z-index: 40; width: 292px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); font-size: 12px; padding: 12px 14px 14px; box-sizing: border-box; }
.prc h6 { margin: 0 0 8px; font: 600 13px var(--f-ui); color: var(--text); display: flex; align-items: baseline; } .prc h6 small { margin-left: auto; font: 11px var(--f-mono); color: var(--dim); }
.prc .r { display: grid; grid-template-columns: 72px auto 1fr; align-items: center; gap: 8px; height: 32px; color: var(--dim); } .prc .r > .m { font: 11px var(--f-mono); text-align: right; }
.prc .st { display: inline-flex; align-items: center; background: var(--groove); border-radius: 5px; height: 24px; } .prc .st b { min-width: 46px; text-align: center; font: 500 12px var(--f-mono); color: var(--text); } .prc .st.n b { min-width: 24px; }
.win .prc .st button { all: unset; width: 22px; height: 24px; text-align: center; color: var(--dim); cursor: pointer; border-radius: 5px; } .win .prc .st button:hover { color: var(--text); background: var(--btn); }
.prc .prseg { display: inline-flex; background: var(--groove); border-radius: 5px; padding: 2px; } .win .prc .prseg button { all: unset; height: 20px; padding: 0 9px; border-radius: 4px; color: var(--dim); cursor: pointer; } .win .prc .prseg button.on { background: var(--btn); color: var(--text); font-weight: 600; }
.prc .sum { margin: 8px 0 12px; color: var(--dim); line-height: 1.45; }
.win .prc .go { all: unset; box-sizing: border-box; width: 100%; height: 30px; border-radius: 6px; background: var(--accent); color: var(--bg); font-weight: 600; text-align: center; cursor: pointer; }
.prbar { position: absolute; z-index: 8; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 14px; height: 40px; padding: 0 7px 0 14px; border-radius: 9px; background: var(--panel); border: 1px solid var(--accent); color: var(--text); font-size: 12px; box-shadow: var(--shadow); white-space: nowrap; }
.prbar b { font: 600 15px var(--f-mono); } .prbar .m { font: 11px var(--f-mono); color: var(--dim); } .prbar .pips { display: inline-flex; gap: 4px; } .prbar .pips i { width: 7px; height: 7px; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--dim); } .prbar .pips i.on { background: var(--accent); box-shadow: none; }
.win .prbar button { all: unset; height: 26px; min-width: 26px; box-sizing: border-box; padding: 0 9px; border-radius: 6px; background: var(--btn); text-align: center; cursor: pointer; } .win .prbar button:hover { background: var(--line); } .win .prbar button.on { background: var(--accent); color: var(--bg); font-weight: 600; } .prbar .bs { display: inline-flex; gap: 5px; }
.win .b.practising { color: var(--accent); box-shadow: inset 0 0 0 1.5px var(--accent); }
.lcd.count .big { color: var(--accent); }
</style>`);

const PR0 = () => ({ shown: false, open: false, on: false, count: 1, from: 60, to: 100, by: 5, every: 2, speed: 60, pass: 0, left: 0, hold: false, was: null });
const PR = PR0(); // shown: only on its own card while it is a proposal
const prRange = () => S.range && S.range.on ? S.range : null;
const prBars = r => { const a = Math.floor(r.a) + 1, b = Math.ceil(r.b); return a === b ? `bar ${a}` : `bars ${a}–${b}`; };
const prBpm = p => `${Math.round(S.bpm * p / 100)} bpm`;
const prWay = () => Math.sign(PR.to - PR.from);
const prNext = s => prWay() < 0 ? Math.max(PR.to, s - PR.by) : Math.min(PR.to, s + PR.by);
function prSum() {
  const r = prRange(); if (!r) return 'Select a range first: it is what comes round.';
  if (PR.from === PR.to) return `Round and round at ${PR.to}%, until you stop.`;
  let s = PR.from, passes = 0, secs = 0; while (s !== PR.to) { passes += PR.every; secs += PR.every * (r.b - r.a + PR.count) * 240 / (S.bpm * s / 100); s = prNext(s); }
  return `At ${PR.to}% after ${passes} passes, about ${secs < 90 ? `${Math.round(secs / 10) * 10} seconds` : `${Math.round(secs / 60)} minutes`}. Then it goes on until you stop.`;
}
function prStart() {
  const r = prRange(); if (!r) { S.msg = 'Select what to practise first'; return render(); }
  if (S.recording) { S.msg = 'Not while recording'; return render(); }
  Object.assign(PR, { open: false, on: true, speed: PR.from, pass: 0, left: PR.count, hold: false, was: { pos: S.pos } });
  S.pos = r.a; S.playFrom = r.a; S.playing = true; S.msg = `Practising ${prBars(r)}: the song itself stays as it is`; render();
}
function prStop() { PR.on = false; S.playing = false; S.pos = PR.was ? PR.was.pos : S.pos; S.playFrom = S.pos; S.msg = `Practice stopped at ${PR.speed}%`; render(); }
function prSpeed(d) { PR.speed = clamp(PR.speed + d * PR.by, 25, 150); PR.pass = 0; PR.left = PR.count; S.pos = prRange().a; S.msg = ''; render(); }
Object.assign(ACT2, {
  prgo: () => PR.on ? prStop() : prStart(),
  prcount: v => { PR.count = +v; render(); },
  prset: v => { const [k, d] = v.split(':'); PR[k] = { from: () => clamp(PR.from + +d, 25, 150), to: () => clamp(PR.to + +d, 25, 150), by: () => clamp(PR.by + Math.sign(d), 1, 25), every: () => clamp(PR.every + Math.sign(d), 1, 16) }[k](); render(); },
  prslow: () => prSpeed(-1), prfast: () => prSpeed(1),
  prhold: () => { PR.hold = !PR.hold; S.msg = PR.hold ? `Stays at ${PR.speed}%` : 'Goes on getting faster'; render(); },
});
const prStep = (k, v, d, cls = '') => `<span class="st ${cls}"><button data-act="prset" data-v="${k}:-${d}">−</button><b>${v}</b><button data-act="prset" data-v="${k}:${d}">+</button></span>`;
const prCard = () => { const r = prRange(); return `<h6>Practise<small>${r ? prBars(r) : 'no range'}</small></h6>
  <div class="r"><span>Count in</span><span class="prseg">${[[0, 'Off'], [1, '1 bar'], [2, '2 bars']].map(([n, t]) => `<button class="${PR.count === n ? 'on' : ''}" data-act="prcount" data-v="${n}">${t}</button>`).join('')}</span><span></span></div>
  <div class="r"><span>Start at</span>${prStep('from', PR.from + '%', 5)}<span class="m">${prBpm(PR.from)}</span></div>
  <div class="r"><span>Go to</span>${prStep('to', PR.to + '%', 5)}<span class="m">${prBpm(PR.to)}</span></div>
  <div class="r" ${PR.from === PR.to ? 'style="opacity:.4"' : ''}><span>${prWay() < 0 ? 'Slower by' : 'Faster by'}</span>${prStep('by', PR.by + '%', 1)}<span></span></div>
  <div class="r" ${PR.from === PR.to ? 'style="opacity:.4"' : ''}><span>Every</span>${prStep('every', PR.every, 1, 'n')}<span>${PR.every === 1 ? 'pass' : 'passes'}</span></div>
  <p class="sum">${prSum()}</p><button class="go" data-act="prgo" ${r ? '' : 'style="opacity:.4"'}>Practise</button>`; };
function prBar() {
  const top = PR.speed === PR.to, pips = Math.min(PR.every, 8);
  return `<span class="m">${prBars(prRange())}</span><b>${PR.speed}%</b><span class="m">${prBpm(PR.speed)}</span>${top || PR.hold ? `<span class="m">pass ${PR.pass + 1}</span>` : `<span class="pips" ${tip(`Pass ${PR.pass + 1} of ${PR.every}, then ${prNext(PR.speed)}%`)}>${Array.from({ length: pips }, (_, i) => `<i class="${i <= PR.pass ? 'on' : ''}"></i>`).join('')}</span><span class="m">then ${prNext(PR.speed)}%</span>`}
    <span class="bs"><button data-act="prslow" ${tip('Slower, from the count-in', '', 'practice.slower')}>−</button><button data-act="prfast" ${tip('Faster, from the count-in', '', 'practice.faster')}>+</button><button class="${PR.hold ? 'on' : ''}" data-act="prhold" ${tip('Stay at this speed', '', 'practice.hold')}>Hold</button><button data-act="prgo" ${tip('Stop practising: the song is as it was', '⇧L', 'practice.toggle')}>Stop</button></span>`;
}
const prLcd = () => { const l = win.querySelector('.lcd'); if (!l) return; const c = PR.on && PR.left > 0; l.classList.toggle('count', c); if (!c) return;
  const left = Math.ceil(PR.left * 4 - 1e-6), big = win.querySelector('#lcdBars'); big.previousElementSibling.textContent = 'count-in'; big.textContent = String(4 - (left - 1) % 4); };
const updateLcdBeforePr = updateLcd;
updateLcd = () => { updateLcdBeforePr(); if (PR.shown) prLcd(); }; // eslint-disable-line no-func-assign
const renderBeforePr = render;
render = () => { // eslint-disable-line no-func-assign
  renderBeforePr(); if (!PR.shown) return;
  const b = win.querySelector('[data-act="loop"]'); if (b) b.classList.toggle('practising', PR.on);
  const v = win.querySelector('#bpm'); if (v && PR.on) { v.textContent = Math.round(S.bpm * PR.speed / 100); v.style.color = 'var(--accent)'; }
  const a = win.querySelector('.arrange'); if (a && PR.on) a.insertAdjacentHTML('beforeend', `<div class="prbar" style="bottom:${(win.querySelector('.pinned')?.offsetHeight || 0) + 12}px">${prBar()}</div>`);
  if (PR.open && b) { const w = win.getBoundingClientRect(), q = b.getBoundingClientRect(), z = w.width / win.offsetWidth || 1, d = document.createElement('div'); d.className = 'prc'; d.style.cssText = `left:${(q.left - w.left) / z - 20}px;top:${(q.bottom - w.top) / z + 8}px`; d.innerHTML = prCard(); win.appendChild(d); }
  prLcd();
};
{ // slower than the song, a bar counted in before each pass, and faster every few
  const tickWas = extraTick;
  extraTick = dt => { // eslint-disable-line no-func-assign
    tickWas(dt); if (!PR.on) return; const r = prRange(); if (!r || !S.playing) return prStop();
    const full = dt * S.bpm / 240, k = PR.speed / 100;
    if (PR.left > 0) { PR.left -= full * k; S.pos = r.a - full; return; }
    S.pos -= full * (1 - k);
    if (S.pos + full < r.b) return;
    PR.pass++; if (!PR.hold && PR.speed !== PR.to && PR.pass >= PR.every) { PR.speed = prNext(PR.speed); PR.pass = 0; }
    PR.left = PR.count; S.pos = r.a - full; render();
  };
}
{ // the card: a right click on the loop's button, or a long press
  const at = e => PR.shown && e.target.closest && e.target.closest('[data-act="loop"]'); let hold = null, held = false;
  const open = () => { PR.open = !PR.open; render(); };
  win.addEventListener('contextmenu', e => { if (!at(e)) return; e.preventDefault(); e.stopImmediatePropagation(); if (!held) open(); }, true);
  win.addEventListener('pointerdown', e => { held = false; if (at(e) && e.pointerType === 'touch') hold = setTimeout(() => { held = true; open(); }, 500);
    else if (PR.open && !e.target.closest('.prc') && !at(e)) { PR.open = false; win.querySelector('.prc')?.remove(); } }, true);
  window.addEventListener('pointerup', () => clearTimeout(hold));
  win.addEventListener('click', e => { if (held && at(e)) { e.preventDefault(); e.stopImmediatePropagation(); } }, true);
  win.addEventListener('keydown', e => { if (!PR.shown || e.target.tagName === 'INPUT' || e.metaKey || e.ctrlKey || e.altKey || !e.shiftKey || e.key.toLowerCase() !== 'l') return; e.preventDefault(); e.stopImmediatePropagation(); ACT2.prgo(); }, true);
}
{ const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(PR, PR0()); }; } // eslint-disable-line no-func-assign
const prDemo = o => { calm(); PR.shown = true; S.lower = false; S.loop = true; S.viewStart = 0; S.range = { a: 10, b: 14, on: true }; S.pos = 10; S.playFrom = 10; S.playing = false; Object.assign(PR, o); };
Object.assign(DEMOS, {
  practice: () => { prDemo({ on: true, speed: 70, pass: 0, left: 0, was: { pos: 10 } }); S.pos = 11.3; S.playing = true; S.msg = 'Practising bars 11–14: the song itself stays as it is'; },
  practicecard: () => { prDemo({ open: true }); S.msg = 'A right click on the loop opens this; ⇧L starts it'; },
  practicecount: () => { prDemo({ on: true, speed: 75, pass: 0, left: 1, was: { pos: 10 } }); S.playing = true; },
  practicetop: () => { prDemo({ on: true, speed: 100, pass: 3, left: 0, was: { pos: 10 } }); S.pos = 12; S.playing = true; S.msg = 'At the song’s own speed: it goes on until you stop'; },
});
