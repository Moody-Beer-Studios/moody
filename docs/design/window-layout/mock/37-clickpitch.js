// The mock of the window, 37: a pitch for each click (proposal, #clickpitch). Over the levels of a bar in the click's
// bars lies a pitch lane: a mark a click, an octave up and down of the sound's own pitch (the line in the middle).
// A drag sets the marks it passes, by the semitone, and sounds them; a double click gives a click its own pitch back.
// An accent sounds a fifth up until it is given a pitch: its mark is faint there. Works by touch as it is.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.cbar .cpit { flex: 0 0 38%; display: flex; gap: 4px; min-height: 34px; touch-action: none; }
.cbar .ccols { touch-action: none; }
.cpc { flex: 1; background: var(--groove); border-radius: 2px; position: relative; cursor: ns-resize; overflow: hidden; }
.cpc::before { content: ""; position: absolute; left: 0; right: 0; top: 50%; height: 1px; background: var(--faint); opacity: .45; }
.cpc b { position: absolute; left: 0; right: 0; opacity: .28; background: var(--text); }
.cpc i { position: absolute; left: 0; right: 0; height: 4px; margin-top: -2px; border-radius: 2px; background: var(--text); }
.cpc.dflt i { opacity: .4; } .cpc.dflt b { opacity: .1; }
.cpc.sil i, .cpc.sil b { display: none; }
.cbar .ccol i, .cpc { pointer-events: auto; }
.cplab { position: fixed; z-index: 90; padding: 2px 7px; border-radius: 4px; background: var(--lit); color: var(--text); font: 11px var(--f-mono); pointer-events: none; white-space: nowrap; }
</style>`);

const CP = { drag: null, ac: null, last: null, tap: null, saved: null, from: null };
const CP_MAX = 12;
const cpOwn = (b, k) => b.pt && b.pt[k] != null;
const cpOf = (b, k) => cpOwn(b, k) ? b.pt[k] : b.lv[k] >= 1 ? 7 : 0; // an accent is a fifth up of itself
const cpText = p => p === 0 ? 'its own pitch' : `${p > 0 ? '+' : '−'}${Math.abs(p)} st`;
const cpY = p => 6 + (CP_MAX - p) / (2 * CP_MAX) * 88; // percent of the lane, a little air at both ends

const cpPitCell = (b, k) => { const p = cpOf(b, k), y = cpY(p);
  return `<b style="top:${Math.min(y, 50)}%;height:${Math.abs(y - 50)}%"></b><i style="top:${y}%"></i>`; };
const cpPitCls = (b, k) => `cpc ${b.lv[k] ? '' : 'sil'} ${cpOwn(b, k) ? '' : 'dflt'}`;
const cpLvCell = (b, k) => { const l = b.lv[k];
  return `<i style="height:${l * 100}%;background:${l >= 1 ? 'var(--accent)' : `color-mix(in srgb, var(--text) ${k % b.split ? 50 : 75}%, transparent)`}"></i>`; };

const renderClickBeforePitch = renderClick;
renderClick = () => { // eslint-disable-line no-func-assign
  const t = document.createElement('div'); t.innerHTML = renderClickBeforePitch();
  t.querySelectorAll('.cbar').forEach((el, i) => { const b = CLICKS[i], cols = el.querySelector('.ccols'); el.dataset.cb = i;
    cols.innerHTML = b.lv.map((l, k) => `<div class="ccol ${l ? '' : 'sil'}" data-ck="${k}">${cpLvCell(b, k)}</div>`).join('');
    cols.insertAdjacentHTML('beforebegin', `<div class="cpit">${b.lv.map((l, k) => `<div class="${cpPitCls(b, k)}" data-ck="${k}">${cpPitCell(b, k)}</div>`).join('')}</div>`); });
  t.querySelector('.hint').textContent = 'Above: pitch, below: level. Drag across the clicks · double-click a pitch for its own · right-click a bar for every bar';
  return t.innerHTML;
};
// One bar drawn again in its place: the element under a finger must stay, or its drag ends
function cpRedraw(i) {
  const el = win.querySelector(`.cbar[data-cb="${i}"]`), b = CLICKS[i]; if (!el) return;
  el.classList.toggle('own', !!b.own);
  el.querySelectorAll('.cpit > div').forEach((c, k) => { c.className = cpPitCls(b, k); c.innerHTML = cpPitCell(b, k); });
  el.querySelectorAll('.ccols > div').forEach((c, k) => { c.className = `ccol ${b.lv[k] ? '' : 'sil'}`; c.innerHTML = cpLvCell(b, k); });
}

// The three sounds, as moody-engine/src/click.rs makes them; the rim's noise keeps its colour, its knock moves
function cpSound(p, level, accent) {
  if (!level) return;
  try { CP.ac = CP.ac || new (window.AudioContext || window.webkitAudioContext)(); CP.ac.resume(); } catch (e) { return; }
  const ac = CP.ac, sr = ac.sampleRate, n = Math.round(.03 * sr), buf = ac.createBuffer(1, n, sr), d = buf.getChannelData(0), kind = S.clickSound || 0, r = 2 ** (p / 12);
  let max = 1e-9;
  for (let i = 0; i < n; i++) { const t = i / sr, sine = hz => Math.sin(2 * Math.PI * hz * r * t), dec = tau => Math.exp(-t / tau);
    let x = kind === 0 ? sine(1000) * dec(.006) : kind === 1 ? (sine(800) + .4 * sine(2150)) * dec(.008) : .7 * (Math.random() * 2 - 1) * dec(.002) + .5 * sine(1700) * dec(.006);
    x *= Math.min(1, i / (.0005 * sr)) * Math.min(1, (n - i) / (n * .2)); d[i] = x; max = Math.max(max, Math.abs(x)); }
  for (let i = 0; i < n; i++) d[i] = d[i] / max * (accent ? .8 : .55) * level;
  const s = ac.createBufferSource(); s.buffer = buf; s.connect(ac.destination); s.start();
}

function cpLabel(e, text) {
  let el = document.querySelector('.cplab'); if (!text) { if (el) el.remove(); return; }
  if (!el) { el = document.createElement('div'); el.className = 'cplab'; win.append(el); }
  const box = win.getBoundingClientRect(), sc = box.width / win.offsetWidth || 1; // the window can be drawn smaller than it is
  el.style.position = 'absolute'; el.style.left = (e.clientX - box.left) / sc + 14 + 'px'; el.style.top = (e.clientY - box.top) / sc - 26 + 'px'; el.textContent = text;
}
function cpDrag(e) {
  const D = CP.drag, el = win.querySelector(`.cbar[data-cb="${D.i}"]`); if (!el) return; const b = CLICKS[D.i];
  const cells = [...el.querySelectorAll(D.pitch ? '.cpit > div' : '.ccols > div')], k = cells.findIndex(c => { const r = c.getBoundingClientRect(); return e.clientX >= r.left - 2 && e.clientX < r.right + 2; });
  if (k < 0) return;
  const r = cells[k].getBoundingClientRect(), f = clamp((e.clientY - r.top) / r.height, 0, 1);
  if (D.pitch) {
    if (!b.lv[k]) return cpLabel(e, 'silent');
    const p = clamp(Math.round(CP_MAX - (f * 100 - 6) / 88 * 2 * CP_MAX), -CP_MAX, CP_MAX);
    if (cpOwn(b, k) && b.pt[k] === p) return cpLabel(e, cpText(p));
    b.pt = b.pt || []; b.pt[k] = p; cpSound(p, b.lv[k], b.lv[k] >= 1); cpLabel(e, cpText(p)); setMsg(`Bar ${D.i + 1}, click ${k + 1}: ${cpText(p)}`);
  } else {
    const up = 1 - f, l = e.metaKey ? Math.round(up * 20) / 20 : [1, .6, .3, 0].reduce((a, x) => Math.abs(x - up) < Math.abs(a - up) ? x : a);
    if (b.lv[k] === l) return;
    b.lv[k] = l; cpSound(cpOf(b, k), l, l >= 1);
  }
  b.own = true; cpRedraw(D.i);
}
win.addEventListener('pointerdown', e => {
  const c = e.target.closest && e.target.closest('.cpit > div, .ccols > div'); if (!c || e.button || e.ctrlKey) return;
  const i = +c.closest('.cbar').dataset.cb, k = +c.dataset.ck, pitch = !!c.closest('.cpit'), now = performance.now(); e.preventDefault();
  if (pitch && CP.tap && CP.tap.i === i && CP.tap.k === k && now - CP.tap.at < 400) { // its own pitch again
    CP.tap = null; const b = CLICKS[i]; if (b.pt) b.pt[k] = null; cpRedraw(i); cpSound(cpOf(b, k), b.lv[k], b.lv[k] >= 1); setMsg(`Bar ${i + 1}, click ${k + 1}: its own pitch again`); return; }
  CP.tap = pitch ? { i, k, at: now } : null; CP.drag = { i, pitch, id: e.pointerId }; cpDrag(e);
});
window.addEventListener('pointermove', e => { if (CP.drag && CP.drag.id === e.pointerId) cpDrag(e); });
['pointerup', 'pointercancel'].forEach(n => window.addEventListener(n, e => { if (CP.drag && CP.drag.id === e.pointerId) { CP.drag = null; cpLabel(e, ''); } }));

// A bar's menu
const cpCopy = (b, own) => ({ split: b.split, own, lv: [...b.lv], pt: b.pt ? [...b.pt] : null });
const ctxExtraBeforePitch = ctxExtra;
ctxExtra = (e, x, y) => { // eslint-disable-line no-func-assign
  const el = e.target.closest && e.target.closest('.cbar'); if (!el || el.dataset.cb == null) return ctxExtraBeforePitch(e, x, y);
  const i = el.dataset.cb; CP.drag = null; cpLabel(e, '');
  menu(x, y, [{ h: `Bar ${+i + 1}` }, { n: 'Every bar like this one', act: 'cpall', v: i }, { n: 'Own pitches again', act: 'cpplain', v: i }, '-', { n: 'Back to the region’s click', act: 'cpback', v: i }]); return true;
};
const csplitBeforePitch = ACT2.csplit;
Object.assign(ACT2, {
  csplit: v => { const [i, n] = v.split(':').map(Number), b = CLICKS[i], was = b.split, old = b.pt; // the beats keep their pitch
    b.pt = old && Array.from({ length: 4 * n }, (_, k) => k % n ? null : old[k / n * was] ?? null); csplitBeforePitch(v); },
  cpall: i => { const b = CLICKS[+i]; CP.region = cpCopy(b, false); CLICKS.forEach((c, k) => { if (k === +i || !c.own) CLICKS[k] = cpCopy(b, false); }); setMsg('The region plays this in every bar; bars of their own keep theirs'); render(); },
  cpplain: i => { CLICKS[+i].pt = null; render(); },
  cpback: i => { CLICKS[+i] = cpCopy(CP.region || { split: 1, lv: [1, .6, .6, .6], pt: null }, false); render(); },
});

// While the mock plays, the clicks sound as the playhead passes them
(function cpTick() {
  requestAnimationFrame(cpTick);
  if (!S.playing || !S.edClick || !S.click) { CP.last = null; return; }
  const i = Math.floor(S.pos), b = CLICKS[i]; if (!b) { CP.last = null; return; }
  const k = Math.floor((S.pos - i) * b.lv.length + 1e-6), at = `${i}:${k}`; if (at === CP.last) return;
  CP.last = at; cpSound(cpOf(b, k), b.lv[k], b.lv[k] >= 1);
})();

const cpOpen = () => { DEMOS.clickp(); if (!CP.saved) CP.saved = CLICKS.map(b => cpCopy(b, b.own)); CP.from = { r: S.range, l: S.loop }; S.pos = 0; S.playFrom = 0; S.viewStart = 0; };
Object.assign(DEMOS, {
  cpitch: () => { cpOpen(); CLICKS[0] = { split: 1, own: true, lv: [1, .6, .6, .6], pt: [12, 0, 5, 0] };
    S.msg = 'Pitch above, level below: drag a mark in the upper half'; },
  cptune: () => { cpOpen(); const up = [0, 4, 7, 4]; [0, 5, 7, 0].forEach((o, i) => { CLICKS[i] = { split: 1, own: true, lv: [1, .6, .6, .6], pt: up.map(p => p + o > 12 ? p + o - 12 : p + o) }; });
    S.range = { a: 0, b: 4, on: true }; S.loop = true; S.msg = 'Four bars, a chord each: Space plays them here'; },
  cpevery: () => { cpOpen(); const b = { split: 2, own: false, lv: [1, .3, .6, .3, .6, .3, .6, .3], pt: [12, 0, 5, 0, 5, 0, 5, 0] }; CP.region = cpCopy(b, false); CLICKS.forEach((_, i) => { CLICKS[i] = cpCopy(b, false); });
    S.msg = 'Right-click a bar, Every bar like this one: the whole region plays it, and a bar can still differ'; },
});
const resetExtrasPitch = resetExtras;
resetExtras = () => { resetExtrasPitch(); CP.region = null; if (CP.saved) { CP.saved.forEach((b, i) => { CLICKS[i] = b; }); CP.saved = null; } if (CP.from) { S.range = CP.from.r; S.loop = CP.from.l; CP.from = null; } }; // eslint-disable-line no-func-assign
