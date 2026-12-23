// The mock of the window, 42: a handle on a fade's curve that bends it (#fades). It shows with the curve, while the
// pointer is over the fade. Up makes the fade rise sooner, down later, and the curve stays under the pointer; the shape
// as it is stays dotted behind it. A double click makes it straight again. A crossfade has one handle, where its two
// curves meet, that bends both. In the list the shape stays ticked, with the bend beside it, and Straighten under it.
'use strict';

const bendText = b => { const n = Math.round(b * 100); return n ? ` ${n > 0 ? '+' : '−'}${Math.abs(n)}%` : ''; };
const BEND_AT = [.8, .5, .5, .7]; // how far along a shape its handle sits: where a bend moves it most, and an S-curve's middle never moves
const BEND_R = 8; // the handle's reach; a finger's is BEND_TOUCH
const BEND_TOUCH = 18;
const bendable = (h, w) => h >= 40 && w >= 30; // a smaller fade keeps the list alone
// The bend that brings the curve of shape i through the gain g at its handle: gain only grows with bend
function bendFor(i, g) { let lo = -1, hi = 1; for (let k = 0; k < 24; k++) { const m = (lo + hi) / 2; fadeBent(i, m, BEND_AT[i]) < g ? lo = m : hi = m; } const b = (lo + hi) / 2; return Math.abs(b) > .995 ? Math.sign(b) : Math.round(b * 100) / 100; }
// Where the handle of a fade is, in the lanes' points; null where it has none
function bendSpot(it, side, y, h) {
  const len = fadeLen(it, side) * PXB; if (it.notes || !bendable(h, len)) return null;
  const i = fadeShape(it, side), u = BEND_AT[i], T0 = y + 2, B0 = y + h - 3;
  return { x: side === 'in' ? (it.a - S.viewStart) * PXB + len * u : (it.b - S.viewStart) * PXB - 1 - len * u, y: B0 - fadeBent(i, fadeBend(it, side), u) * (B0 - T0), T0, B0, i };
}
function bendSpotX(p, y, h) {
  const T0 = y + 2, B0 = y + h - 3, i = FADEX.i; if (!bendable(h, p[3] * PXB)) return null;
  return { x: (p[0] - S.viewStart) * PXB, y: B0 - fadeBent(i, FADEX.bend || 0, .5) * (B0 - T0), T0, B0, i };
}

const hitLanesBeforeBend = hitLanes; let bendReach = BEND_R;
hitLanes = (mx, my) => { // eslint-disable-line no-func-assign
  const h = hitLanesBeforeBend(mx, my), row = h.row; if (!row || S.tool !== 'select') return h;
  const near = q => q && Math.hypot(q.x - mx, q.y - my) <= bendReach;
  if (row.kind === 'track' && LANES[row.t.id]) { const P = COMP[row.t.id], i = P.findIndex((p, k) => k && p[3] && Math.abs(P[k - 1][1] - p[0]) < 1e-6 && Math.abs(h.b - p[0]) <= p[3] / 2);
    if (i > 0) { h.over = P[i][0]; if (near(bendSpotX(P[i], row.y, row.h))) { h.cut = i; h.zone = 'bendX'; h.it = h.piece = null; return h; } } }
  if (h.it && h.audio && !h.it.pseudo) for (const side of ['in', 'out']) if (near(bendSpot(h.it, side, row.y, row.h))) h.zone = side === 'in' ? 'bendIn' : 'bendOut';
  return h;
};
const isBend = h => h && /^bend/.test(h.zone || '');
const cursorForBeforeBend = cursorFor;
cursorFor = h => isBend(h) ? 'ns-resize' : cursorForBeforeBend(h); // eslint-disable-line no-func-assign

function bendDot(x, C, q, lit) { x.beginPath(); x.arc(q.x, q.y, lit ? 5 : 4, 0, 7); x.fillStyle = lit ? C.acc : C.panel; x.fill(); x.strokeStyle = C.acc; x.lineWidth = 1.5; x.stroke(); }
function bendGhost(x, C, i, from, to, T0, B0) { // the shape as it is
  x.strokeStyle = C.text; x.globalAlpha = .5; x.lineWidth = 1; x.setLineDash([2, 3]); x.beginPath();
  for (let k = 0; k <= 40; k++) { const px = from + (to - from) * k / 40, py = B0 - FADES[i][1](k / 40) * (B0 - T0); k ? x.lineTo(px, py) : x.moveTo(px, py); } x.stroke(); x.setLineDash([]); x.globalAlpha = 1;
}
const drawItemBeforeBend = drawItem;
drawItem = (x, C, it, a, b, y0, h, c, o = {}) => { // eslint-disable-line no-func-assign
  const held = drag && drag.kind === 'bend' && drag.it === it ? drag.side : '';
  drawItemBeforeBend(x, C, it, a, b, y0, h, c, o);
  if (it.pseudo || o.midi || FADE.open || (drag && !held)) return;
  const hot = S.hot && S.hot.it === it ? S.hot : null; if (!hot && !held) return;
  ['in', 'out'].forEach(side => { const q = bendSpot(it, side, y0, h), lit = held === side || (hot && isBend(hot) && fadeSide(hot.zone) === side); if (!q) return;
    if (!lit && (held || !hot || (side === 'in' ? hot.b - it.a : it.b - hot.b) > fadeLen(it, side))) return;
    const e0 = side === 'in' ? C.bx(it.a) : C.bx(it.b) - 1, e1 = side === 'in' ? C.bx(it.a + it.fi) : C.bx(it.b - it.fo) - 1;
    if (lit && fadeBend(it, side)) bendGhost(x, C, q.i, e0, e1, q.T0, q.B0);
    bendDot(x, C, q, lit); });
};
const xfadeBeforeBend = xfade;
xfade = (x, C, a, b, y0, h, hot) => { // eslint-disable-line no-func-assign
  const held = drag && drag.kind === 'bend' && drag.side === 'x', over = S.hot && Math.abs((S.hot.over ?? -9) - (a + b) / 2) < 1e-6;
  xfadeBeforeBend(x, C, a, b, y0, h, hot || over); if (!over || FADEX.peek != null || (drag && !held)) return;
  const q = bendSpotX([(a + b) / 2, 0, 0, b - a], y0, h), lit = held || isBend(S.hot); if (!q) return;
  if (lit && FADEX.bend) { bendGhost(x, C, q.i, C.bx(a), C.bx(b), q.T0, q.B0); bendGhost(x, C, q.i, C.bx(b), C.bx(a), q.T0, q.B0); }
  bendDot(x, C, q, lit);
  if (!lit) return;
  const txt = `${((b - a) * 240 / S.bpm).toFixed(2)} s · ${FADES[FADEX.i][0]}${bendText(FADEX.bend || 0)}`; x.font = '500 11px "JetBrains Mono", monospace';
  const tw = x.measureText(txt).width + 10, lx = clamp(q.x + 12, 2, C.W - tw - 2); x.fillStyle = C.panel; x.fillRect(lx, q.T0 + 12, tw, 16); x.strokeStyle = C.acc; x.lineWidth = 1; x.strokeRect(lx + .5, q.T0 + 12.5, tw - 1, 15); x.fillStyle = C.text; x.fillText(txt, lx + 5, q.T0 + 24);
};

// The press, the drag and the double click. ⇧ is fine, as on the gain; Escape gives the bend back
const bendSet = (d, b) => { if (d.side === 'x') FADEX.bend = b; else d.it[d.side === 'in' ? 'bi' : 'bo'] = b; };
const bendName = side => side === 'x' ? 'Crossfade' : `Fade ${side}`;
const lanesPressBeforeBend = lanesPress; let bendPress = null;
lanesPress = (mx, my, e) => { // eslint-disable-line no-func-assign
  bendReach = e.pointerType === 'touch' ? BEND_TOUCH : BEND_R; const h = hitLanes(mx, my); bendReach = BEND_R;
  if (!isBend(h) || e.button) { bendPress = null; if (e.pointerType === 'touch') S.hot = h; return lanesPressBeforeBend(mx, my, e); } // a finger has no hover: a tap on a fade shows its handle
  const side = h.zone === 'bendX' ? 'x' : fadeSide(h.zone), it = side === 'x' ? null : h.it, two = bendPress && bendPress.it === it && bendPress.side === side && e.timeStamp - bendPress.at < 500;
  bendPress = two ? null : { it, side, at: e.timeStamp }; S.hot = h;
  if (it && !it.sel) { desel(); it.sel = true; }
  const q = it ? bendSpot(it, side, h.row.y, h.row.h) : bendSpotX(COMP[h.row.t.id][h.cut], h.row.y, h.row.h), b0 = it ? fadeBend(it, side) : FADEX.bend || 0;
  const d = { kind: 'bend', zone: h.zone, it, side, q, y: e.clientY, py: q.y, b0 };
  if (two) { bendSet(d, 0); setMsg(`${bendName(side)}: ${FADES[q.i][0]}, straight again`); } else drag = d;
  drawLanes();
};
window.addEventListener('pointermove', e => {
  if (!drag || drag.kind !== 'bend') return; const d = drag, { T0, B0, i } = d.q;
  if (!d.moved && Math.abs(e.clientY - d.y) < 2) return;
  d.py += (e.clientY - (d.last ?? d.y)) * (e.shiftKey ? .2 : 1); d.last = e.clientY; d.moved = true;
  bendSet(d, bendFor(i, (B0 - d.py) / (B0 - T0))); drawLanes();
});
window.addEventListener('pointerup', () => { if (drag && drag.kind === 'bend') { const d = drag; setTimeout(() => { if (d.moved) setMsg(`${bendName(d.side)}: ${FADES[d.q.i][0]}${bendText(d.it ? fadeBend(d.it, d.side) : FADEX.bend) || ', straight'}`); drawLanes(); }); } }, true);
window.addEventListener('keydown', e => { if (e.key !== 'Escape' || !drag || drag.kind !== 'bend') return; bendSet(drag, drag.b0); drag = null; setMsg('Took the bend back'); drawLanes(); e.stopPropagation(); e.preventDefault(); }, true);

// In the list: the bend at the right of the ticked shape, whose picture is bent too, and a line that takes it away
const fadeLinesBeforeBend = fadeLines;
fadeLines = (it, side) => { // eslint-disable-line no-func-assign
  const lines = fadeLinesBeforeBend(it, side), b = fadeLen(it, side) ? fadeBend(it, side) : 0; if (!b) return lines;
  const on = lines.find(l => l.t === 'on'); if (on) on.k = bendText(b).trim();
  lines.splice(lines.findIndex(l => l.act === 'fadelen'), 0, { n: 'Straighten', act: 'fadestraight', v: side }); return lines;
};
ACT2.fadestraight = side => { FADE.peek = FADE.open = null; closeFloats(); if (side === 'x') FADEX.bend = 0; else fadeItems().forEach(it => { it[side === 'in' ? 'bi' : 'bo'] = 0; }); setMsg(`${bendName(side)}: straight again`); drawLanes(); };
const menuHTMLBeforeBend = menuHTML;
menuHTML = items => { // eslint-disable-line no-func-assign
  if (FADEX.bend) { const xs = items.filter(l => l.act === 'fadeshape' && /^x:/.test(l.v)); if (xs.length && !items.some(l => l.act === 'fadestraight')) { xs.find(l => l.t === 'on').k = bendText(FADEX.bend).trim(); items.splice(items.indexOf(xs[xs.length - 1]) + 1, 0, { n: 'Straighten', act: 'fadestraight', v: 'x' }); } }
  return menuHTMLBeforeBend(items).replace(/class="mi" data-act="fadestraight"/g, 'class="mi fadeline" data-act="fadestraight"');
};
const bentPictures = m => m.querySelectorAll('.mi[data-act="fadeshape"][data-t="on"]').forEach(l => { const [side, i] = l.dataset.v.split(':'), it = fadeItems()[0], b = side === 'x' ? FADEX.bend : it && fadeBend(it, side); if (b) l.style.setProperty('--curve', fadeCurve(+i, side === 'out', b)); });
new MutationObserver(l => l.forEach(r => r.addedNodes.forEach(n => { if (n.classList && n.classList.contains('menu')) bentPictures(n); }))).observe(win, { childList: true });

// The states: the pointer on the handle of a fade that is bent already, ready to drag
const bendDemo = () => { fadeDemo(fadeOn('bendOut'), 'hover'); Object.assign(ITEMS.vox[0], { fo: 4, so: 2, bo: .4 }); S.viewStart = 9; S.msg = 'Drag the dot up or down; a double click straightens the fade'; };
const bendDemoX = () => { fadeDemo(h => h.zone === 'bendX' && h.row.t.id === 'gr', 'hover'); FADEX.bend = -.35; COMP.gr[2][3] = 3; S.viewStart = 9; S.msg = 'One dot bends both: up keeps more of both sounds in the middle'; };
const bendDemoList = () => { DEMOS.fades(); Object.assign(ITEMS.vox[0], { fo: 4, so: 2, bo: .4 }); S.msg = 'A bent fade in the list: its shape stays ticked, with how far it is bent, and Straighten takes the bend away'; };
Object.assign(DEMOS, { fadesbend: bendDemo, fadesbendx: bendDemoX, fadesbendlist: bendDemoList });
const resetExtrasBend = resetExtras;
resetExtras = () => { resetExtrasBend(); FADEX.bend = 0; if (COMP.gr[2]) COMP.gr[2][3] = .5; Object.assign(ITEMS.vox[0], { bi: 0, bo: 0 }); }; // eslint-disable-line no-func-assign
