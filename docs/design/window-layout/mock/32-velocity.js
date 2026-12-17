// The mock of the window, 32: a velocity curve for each MIDI input (proposal, #velocity). Settings gains a MIDI place:
// the inputs Moody sees, and for the one chosen how hard it has to be played for a loud note: a curve from the velocity
// played to the velocity heard, recorded and passed on. Notes played show on it as dots; a press on the picture plays one.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.vcw { display: grid; grid-template-columns: 200px 1fr; gap: 16px; padding-top: 4px; }
.vcw .ports { display: grid; gap: 2px; align-content: start; }
.vcw .port { display: flex; flex-direction: column; gap: 1px; padding: 6px 10px; border-radius: 5px; color: var(--text); cursor: pointer; text-align: left; }
.vcw .port small { color: var(--faint); font-size: 10.5px; } .vcw .port:hover { background: var(--btn); } .vcw .port.on { background: var(--sel); }
.vcw .seg { display: flex; gap: 4px; margin-bottom: 8px; align-items: center; } .vcw .seg > span { min-width: 92px; color: var(--dim); }
.vcw .pic { display: flex; gap: 14px; align-items: flex-start; }
#vcpic { width: 300px; height: 230px; display: block; touch-action: none; cursor: crosshair; background: var(--groove); border-radius: 6px; }
#vcpic .hd { cursor: ns-resize; } #vcpic .vg { stroke: var(--line); stroke-width: 1; } #vcpic .gt { fill: var(--faint); font-size: 10px; }
.vcw .side { display: grid; gap: 2px; width: 210px; } .vcw .side .param .g { touch-action: none; }
.vcw .last { font: 11px var(--f-mono); color: var(--dim); margin: 6px 0 0; }
.vcw .note { font-size: 11px; color: var(--faint); line-height: 1.4; margin-top: 10px; max-width: 560px; }
</style>`);

// a curve: what is heard for what is played. bend 0 is even; above 0 lighter (loud comes sooner), below heavier
const VC_SHAPES = { Light: .9, Even: 0, Heavy: -.9 };
const VC_PORTS = [
  { n: 'Keystation 61', what: 'keys · USB', shape: 'Light', bend: .9, lo: 1, hi: 127, fixed: 100 },
  { n: 'HX Stomp', what: 'controllers · USB', shape: 'Even', bend: 0, lo: 1, hi: 127, fixed: 100 },
  { n: 'Network session 1', what: 'from another computer', shape: 'Even', bend: 0, lo: 1, hi: 127, fixed: 100 },
];
const VC = { port: 0, dots: [], drag: null };
const vcOut = (p, v) => p.shape === 'Fixed' ? p.fixed : Math.round(clamp(p.lo + (p.hi - p.lo) * (v / 127) ** (2 ** -p.bend), 1, 127));
function vcPicture(p) {
  const W = 300, H = 230, m = 18, X = v => m + v / 127 * (W - 2 * m), Y = v => H - m - v / 127 * (H - 2 * m);
  let d = ''; for (let v = 1; v <= 127; v += 2) d += (d ? 'L' : 'M') + X(v).toFixed(1) + ' ' + Y(vcOut(p, v)).toFixed(1);
  const hx = X(64), hy = Y(vcOut(p, 64)), fixed = p.shape === 'Fixed';
  const dots = VC.dots.map(([i, o, age], k) => `<circle cx="${X(i)}" cy="${Y(o)}" r="${k === VC.dots.length - 1 ? 4.5 : 3}" fill="var(--accent)" opacity="${k === VC.dots.length - 1 ? 1 : .25 + .5 * k / VC.dots.length}"/>`).join('');
  return `<svg id="vcpic" viewBox="0 0 ${W} ${H}" ${tip('The velocity played, along; the velocity heard, up. Press anywhere to play a note that hard; drag the round handle to bend the curve')}>
    <line class="vg" x1="${X(0)}" x2="${X(127)}" y1="${Y(0)}" y2="${Y(127)}" stroke-dasharray="3 3"/>
    ${[32, 64, 96].map(v => `<line class="vg" x1="${X(v)}" x2="${X(v)}" y1="${m}" y2="${H - m}" opacity=".4"/><line class="vg" x1="${m}" x2="${W - m}" y1="${Y(v)}" y2="${Y(v)}" opacity=".4"/>`).join('')}
    <path d="${d}" fill="none" stroke="var(--text)" stroke-width="2"/>${dots}
    ${fixed ? '' : `<circle class="hd" data-vchd="1" cx="${hx}" cy="${hy}" r="7" fill="var(--panel)" stroke="var(--text)" stroke-width="2"/>`}
    <text class="gt" x="${W - m}" y="${H - 5}" text-anchor="end">played →</text><text class="gt" x="${m - 12}" y="${m - 6}">heard ↑</text></svg>`;
}
function vcRow(n, v, lo, hi, key) { return `<div class="param"><span>${n}</span><span class="v">${v}</span><div class="g" data-vcrow="${key}"><i style="width:${(v - lo) / (hi - lo) * 100}%"></i></div></div>`; }
function vcMain() {
  const p = VC_PORTS[VC.port], last = VC.dots.at(-1);
  const shapes = [...Object.keys(VC_SHAPES), 'Fixed'].map(s => sbt(s, p.shape === s, 'vcshape', s, tip({ Light: 'Loud notes come sooner: for a keyboard that feels heavy', Even: 'Heard as played', Heavy: 'Loud notes take more: for a keyboard that plays loud too easily', Fixed: 'Every note at one velocity' }[s]))).join('');
  return `<div class="vcw"><div class="ports">${VC_PORTS.map((q, i) => `<button class="port ${i === VC.port ? 'on' : ''}" data-act="vcport" data-v="${i}">${esc(q.n)}<small>${esc(q.what)} · ${q.shape === 'Fixed' ? 'fixed ' + q.fixed : q.shape === 'Own' ? 'own curve' : q.shape.toLowerCase()}</small></button>`).join('')}</div>
    <div><div class="seg"><span>Velocity curve</span>${shapes}${p.shape === 'Own' ? '<span style="color:var(--faint);min-width:0">· your own</span>' : ''}</div>
    <div class="pic">${vcPicture(p)}<div class="side">${p.shape === 'Fixed' ? vcRow('Fixed at', p.fixed, 1, 127, 'fixed') : vcRow('Softest', p.lo, 1, 127, 'lo') + vcRow('Loudest', p.hi, 1, 127, 'hi')}
      <div class="last">${last ? `last note: ${last[0]} played → ${last[1]} heard` : 'play the keyboard: each note shows as a dot'}</div></div></div>
    <div class="note">Applied as the notes come in, to every track that hears this input: what is heard is what is recorded, so the curve is in the item. A curve goes with the input’s name, so the keyboard keeps it on another day or another port. The Piano’s keys on the screen and the trackpad have their own touch.</div></div></div>`;
}
// Settings gains MIDI after Audio
(() => { const rest = Object.keys(PLACES).slice(Object.keys(PLACES).indexOf('Audio') + 1).map(k => [k, PLACES[k]]); rest.forEach(([k]) => delete PLACES[k]);
  PLACES.MIDI = ['This machine’s: kept in settings.json, by the name of the input', []]; rest.forEach(([k, v]) => { PLACES[k] = v; }); })();
const drawSettingsBeforeVc = drawSettings;
drawSettings = () => { drawSettingsBeforeVc(); if (S.settings !== 'MIDI') return; // eslint-disable-line no-func-assign
  const m = win.querySelector('.setw .main'); m.insertAdjacentHTML('beforeend', vcMain()); };
const vcRedraw = () => { const v = win.querySelector('.vcw'); if (!v) return; const t = document.createElement('div'); t.innerHTML = vcMain(); v.replaceWith(t.firstElementChild); };
function vcPlay(i) { const p = VC_PORTS[VC.port], o = vcOut(p, i); VC.dots.push([i, o]); if (VC.dots.length > 8) VC.dots.shift(); setMsg(`${p.n}: played ${i}, heard ${o}`); vcRedraw(); }

win.addEventListener('pointerdown', e => {
  const pic = e.target.closest && e.target.closest('#vcpic'), row = e.target.closest && e.target.closest('[data-vcrow]'); if (!pic && !row) return;
  e.preventDefault(); e.stopImmediatePropagation(); hideTip(); const p = VC_PORTS[VC.port];
  if (row) { VC.drag = { kind: 'row', key: row.dataset.vcrow, x: e.clientX, w: row.clientWidth, v0: p[row.dataset.vcrow], id: e.pointerId }; return; }
  if (e.target.closest('[data-vchd]')) { VC.drag = { kind: 'bend', y: e.clientY, h: pic.getBoundingClientRect().height, b0: p.bend, id: e.pointerId }; return; }
  const r = pic.getBoundingClientRect(), x = (e.clientX - r.left) / r.width * 300; vcPlay(Math.round(clamp((x - 18) / 264 * 127, 1, 127)));
}, true);
window.addEventListener('pointermove', e => {
  const d = VC.drag; if (!d || d.id !== e.pointerId) return; const p = VC_PORTS[VC.port];
  if (d.kind === 'bend') { p.bend = clamp(d.b0 + (d.y - e.clientY) / d.h * 4, -2, 2); const s = Object.entries(VC_SHAPES).find(([, b]) => Math.abs(b - p.bend) < .05); p.shape = s ? s[0] : 'Own'; }
  else { const v = Math.round(clamp(d.v0 + (e.clientX - d.x) / d.w * 126, 1, 127)); p[d.key] = v; if (d.key === 'lo') p.hi = Math.max(p.hi, v); if (d.key === 'hi') p.lo = Math.min(p.lo, v); }
  VC.dots = VC.dots.map(([i]) => [i, vcOut(p, i)]); vcRedraw();
});
window.addEventListener('pointerup', e => { if (VC.drag && VC.drag.id === e.pointerId) { VC.drag = null; const p = VC_PORTS[VC.port]; setMsg(`${p.n}: ${p.shape === 'Fixed' ? 'every note at ' + p.fixed : p.shape === 'Own' ? 'your own curve' : p.shape.toLowerCase()}, ${p.lo} to ${p.hi}`); } });

Object.assign(ACT2, {
  vcport: v => { VC.port = +v; VC.dots = []; render(); },
  vcshape: s => { const p = VC_PORTS[VC.port]; p.shape = s; if (s in VC_SHAPES) p.bend = VC_SHAPES[s]; VC.dots = VC.dots.map(([i]) => [i, vcOut(p, i)]); render(); },
});
const resetExtrasVc = resetExtras;
resetExtras = () => { resetExtrasVc(); VC.port = 0; VC.dots = []; Object.assign(VC_PORTS[0], { shape: 'Light', bend: .9, lo: 1, hi: 127, fixed: 100 }); };
Object.assign(DEMOS, {
  velocity: () => { calm(); S.settings = 'MIDI'; VC.dots = [22, 41, 58, 64, 77, 90, 104].map(i => [i, vcOut(VC_PORTS[0], i)]);
    S.msg = 'Settings › MIDI: the Keystation feels heavy, so a light curve gives loud notes sooner. Press the picture to play a note'; },
  velocityfixed: () => { DEMOS.velocity(); Object.assign(VC_PORTS[0], { shape: 'Fixed', fixed: 100 }); VC.dots = VC.dots.map(([i]) => [i, 100]); S.msg = 'Fixed: every note at 100, however it is played'; },
});
