// The mock of the window, 41: choosing a fade's shape from a list (#fades). A right click on a fade's corner
// or handle lists the four shapes, each with its curve, the one it has ticked; the same lines are in the item's menu
// under Fade in › and Fade out ›. Resting on a line draws that shape on the item before it is chosen. A crossfade's
// menu has its shapes the same way. On the handle a label says the length and the shape.
'use strict';

const fadeCurve = (i, out, bend = 0) => { // a line's picture: the shape itself, falling for a fade out
  let d = ''; for (let k = 0; k <= 16; k++) { const u = k / 16, y = 11 - fadeBent(i, bend, out ? 1 - u : u) * 9; d += `${k ? 'L' : 'M'}${(1 + u * 18).toFixed(1)} ${y.toFixed(1)}`; }
  return `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns='http://www.w3.org/2000/svg' width='20' height='13'><path d='${d}' fill='none' stroke='black' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'/></svg>`)}")`;
};
document.head.insertAdjacentHTML('beforeend', `<style>
.menu .mi[data-act="fadeshape"] { position: relative; padding-left: 24px; }
.menu .mi[data-act="fadeshape"]::before { content: ''; width: 20px; height: 13px; flex: none; background: currentColor; opacity: .75; -webkit-mask: var(--curve) center / 20px 13px no-repeat; mask: var(--curve) center / 20px 13px no-repeat; }
.menu .mi[data-act="fadeshape"][data-t="on"]::after { content: '✓'; position: absolute; left: 8px; }
.menu .mi.fadeline { padding-left: 24px; }
.menu .mi.sub.fadeopen > .subm { display: block; }
.menu:has(.mi.sub:hover) .mi.sub.fadeopen:not(:hover) > .subm { display: none; }
${['in', 'out', 'x'].flatMap(side => FADES.map((_, i) => `.menu .mi[data-act="fadeshape"][data-v="${side}:${i}"] { --curve: ${fadeCurve(i, side === 'out')}; }`)).join('\n')}
</style>`);

const fadeItems = () => allItems().filter(i => i.sel && !i.notes);
const fadeLen = (it, side) => (side === 'in' ? it.fi : it.fo) || 0;
const fadeSide = zone => ({ fadeIn: 'in', bendIn: 'in', fadeOut: 'out', bendOut: 'out' })[zone] || ''; // the corner, or the handle on the curve (42)
const fadeSecs = (it, side) => fadeLen(it, side) * 240 / S.bpm;
const FADEX = { i: 1 }; // the crossfades' shape, one for all of them here
// The lines of one fade: the shapes, its length, taking it away
function fadeLines(it, side) {
  const len = fadeLen(it, side), now = (side === 'in' ? it.si : it.so) ?? 2;
  return [...FADES.map(([n], i) => ({ n, act: 'fadeshape', v: `${side}:${i}`, t: len && i === now ? 'on' : '' })), '-',
    { n: 'Length…', k: len ? fadeSecs(it, side).toFixed(2) + ' s' : 'none', act: 'fadelen', v: side }, ...(len ? [{ n: 'Remove fade', act: 'fadeoff', v: side }] : [])];
}
const fadeHead = (it, side) => `Fade ${side}${fadeLen(it, side) ? ` · ${fadeSecs(it, side).toFixed(2)} s` : ''}`;

Object.assign(ACT2, {
  fadeshape: v => { const [side, n] = v.split(':'), i = +n; FADE.peek = FADE.open = null; closeFloats();
    if (side === 'x') { FADEX.i = i; setMsg(`Crossfade: ${FADES[i][0]}`); return drawLanes(); }
    const its = fadeItems(), had = its.filter(it => fadeLen(it, side)); if (!had.length) return fadeAsk(side, i);
    had.forEach(it => { it[side === 'in' ? 'si' : 'so'] = i; }); setMsg(`Fade ${side}: ${FADES[i][0]}${had.length > 1 ? `, on ${had.length} items` : ''}`); drawLanes(); },
  fadelen: side => { FADE.open = null; closeFloats(); fadeAsk(side); },
  fadeoff: side => { FADE.peek = FADE.open = null; closeFloats(); fadeItems().forEach(it => { it[side === 'in' ? 'fi' : 'fo'] = 0; }); setMsg(`Removed the fade ${side}`); drawLanes(); },
});
// The palette asks for the length, which starts as it is; a shape chosen for a fade that is not there comes with it
function fadeAsk(side, shape) {
  const its = fadeItems(), first = its[0]; if (!first) return setMsg('Select an item first');
  const now = fadeSecs(first, side).toFixed(2), cmd = { n: `Set fade ${side}`, id: `item.set_fade_${side}`, args: [['Seconds', now, 'Fade length; empty keeps the one each item has']], typed: now };
  cmd.f = () => { const secs = parseFloat(cmd.typed.replace(',', '.')); if (!(secs >= 0)) return;
    its.forEach(it => { const o = side === 'in' ? it.fo : it.fi; it[side === 'in' ? 'fi' : 'fo'] = clamp(secs * S.bpm / 240, 0, it.b - it.a - o); if (shape != null) it[side === 'in' ? 'si' : 'so'] = shape; });
    setMsg(`Fade ${side}: ${secs.toFixed(2)} s · ${FADES[(side === 'in' ? first.si : first.so) ?? 2][0]}`); drawLanes(); };
  S.pal = { mode: 'options', q: '', hi: 0, cmd }; hideTip(); drawPal();
}
win.addEventListener('input', e => { if (e.target.id === 'palf0' && S.pal && S.pal.cmd && 'typed' in S.pal.cmd) S.pal.cmd.typed = e.target.value; });

// Resting on a shape draws it on the selected items; leaving the line, or the menu closing, gives theirs back
function fadePeek(line) {
  const [side, i] = line ? line.dataset.v.split(':') : [], was = FADE.peek;
  FADE.peek = line && side !== 'x' ? { side, i: +i } : null; const wasX = FADEX.peek; FADEX.peek = side === 'x' ? +i : null;
  if (line && side !== 'x') FADE.open = side;
  if (was !== FADE.peek || wasX !== FADEX.peek) drawLanes();
}
win.addEventListener('mouseover', e => { const l = e.target.closest('.mi[data-act="fadeshape"]'); if (l || FADE.peek || FADEX.peek != null) fadePeek(l); });
new MutationObserver(() => { if ((FADE.peek || FADE.open || FADEX.peek != null) && !win.querySelector(':scope > .menu')) { FADE.peek = FADE.open = FADEX.peek = null; drawLanes(); } }).observe(win, { childList: true });

// A right click on a fade's corner or handle: its own list, in place of the item's menu. It opens under the row, so
// that the item it changes stays in sight; a crossfade's does too
const fadeUnder = (el, row) => { const r = el.getBoundingClientRect(), w = win.getBoundingClientRect(); return r.top - w.top + row.y + row.h + 4; };
const ctxExtraBeforeFades = ctxExtra;
ctxExtra = (e, x, y) => { // eslint-disable-line no-func-assign
  if (e.target.id === 'lanes') { const r = e.target.getBoundingClientRect(), h = hitLanes(e.clientX - r.left, e.clientY - r.top), side = fadeSide(h.zone);
    if (side && h.it && !h.it.pseudo && h.row.t.kind === 'audio') { if (!h.it.sel) { desel(); h.it.sel = true; }
      menu(x, fadeUnder(e.target, h.row), [{ h: fadeHead(h.it, side) }, ...fadeLines(h.it, side)]); FADE.open = side; drawLanes(); return true; }
    if (h.cut != null && COMP[h.row.t.id][h.cut][3]) y = fadeUnder(e.target, h.row); }
  return ctxExtraBeforeFades(e, x, y);
};
// The item's menu: Gain and fades › becomes Gain ›, Fade in › and Fade out ›; a crossfade's has its shapes at the top
const ctxMenuBeforeFades = ctxMenu;
ctxMenu = (...a) => { // eslint-disable-line no-func-assign
  if (!['item', 'take', 'xfade'].includes(a[2])) return ctxMenuBeforeFades(...a);
  const plain = menu, it = fadeItems()[0];
  menu = (x, y, items) => { // eslint-disable-line no-func-assign
    const subs = it ? ['in', 'out'].map(side => ({ n: `Fade ${side}`, sub: fadeLines(it, side) })) : [];
    const g = items.findIndex(i => i.n === 'Gain and fades'), f = items.findIndex(i => i.n === 'Set fade in'), xs = items.findIndex(i => i.n === 'Set crossfade shape');
    if (g >= 0 && it) items.splice(g, 1, { n: 'Gain', sub: items[g].sub.filter(i => i !== '-' && !/fade/.test(i.n)) }, ...subs);
    else if (f >= 0 && it) items.splice(f, 2, ...subs);
    if (xs >= 0) { items.splice(xs, 1); items.splice(1, 0, ...[1, 2].map(i => ({ n: FADES[i][0], act: 'fadeshape', v: `x:${i}`, t: FADEX.i === i ? 'on' : '' })), '-'); }
    plain(x, y, items); };
  try { return ctxMenuBeforeFades(...a); } finally { menu = plain; } // eslint-disable-line no-func-assign
};
// The lines beside the shapes start where their names do
const menuHTMLBeforeFades = menuHTML;
menuHTML = items => menuHTMLBeforeFades(items).replace(/class="mi" data-act="(fadelen|fadeoff)"/g, 'class="mi fadeline" data-act="$1"'); // eslint-disable-line no-func-assign

// A crossfade drawn in its shape
xfade = (x, C, a, b, y0, h, hot) => { // eslint-disable-line no-func-assign
  const X0 = C.bx(a), X1 = C.bx(b), T0 = y0 + 2, B0 = y0 + h - 3, g = u => fadeBent(FADEX.peek ?? FADEX.i, FADEX.bend || 0, u), n = 24;
  x.fillStyle = C.xf; x.globalAlpha = hot || FADEX.peek != null ? .34 : .1; x.fillRect(X0, T0, X1 - X0, B0 - T0); x.globalAlpha = 1;
  x.strokeStyle = C.xf; x.lineWidth = hot ? 1.5 : 1; x.beginPath();
  [u => g(1 - u), g].forEach(f => { for (let k = 0; k <= n; k++) { const px = X0 + (X1 - X0) * k / n, py = B0 - f(k / n) * (B0 - T0); k ? x.lineTo(px, py) : x.moveTo(px, py); } }); x.stroke();
};
// On the handle, and while it is dragged: the fade's length and shape beside it
const drawItemBeforeFades = drawItem;
drawItem = (x, C, it, a, b, y0, h, c, o = {}) => { // eslint-disable-line no-func-assign
  drawItemBeforeFades(x, C, it, a, b, y0, h, c, o);
  const held = drag && (drag.kind === 'item' || drag.kind === 'bend') && drag.it === it && drag.zone, zone = held || (!drag && !FADE.open && S.hot && S.hot.it === it && S.hot.zone), side = fadeSide(zone);
  if (!side || !fadeLen(it, side)) return;
  const txt = `${fadeSecs(it, side).toFixed(2)} s · ${FADES[fadeShape(it, side)][0]}${bendText(fadeBend(it, side))}`, at = side === 'in' ? C.bx(it.a + it.fi) : C.bx(it.b - it.fo) - 1;
  x.font = '500 11px "JetBrains Mono", monospace'; const tw = x.measureText(txt).width + 10, lx = clamp(side === 'in' ? at + 8 : at - 8 - tw, 2, C.W - tw - 2), T0 = y0 + 2;
  x.fillStyle = C.panel; x.fillRect(lx, T0 + 12, tw, 16); x.strokeStyle = C.acc; x.lineWidth = 1; x.strokeRect(lx + .5, T0 + 12.5, tw - 1, 15); x.fillStyle = C.text; x.fillText(txt, lx + 5, T0 + 24);
};

// The states. A real right click where the fade (or the item, or the crossfade) lies, found by asking the lanes
function fadeDemo(find, then) {
  calm(); S.lower = false; S.playing = false; S.recording = false; S.viewStart = 4; S.range = null; desel(); S.sel = new Set(['vox']); Object.assign(ITEMS.vox[0], { fi: .5, fo: 2, si: 2, so: 2 });
  setTimeout(() => { const c = win.querySelector('#lanes'); if (!c) return; const r = c.getBoundingClientRect();
    for (let y = 3; y < r.height; y += 3) for (let x = 6; x < r.width; x += 3) { const h = hitLanes(x, y + 2); if (!find(h) || !find(hitLanes(x, y)) || !find(hitLanes(x + 1, y + 4))) continue;
      const at = { bubbles: true, cancelable: true, clientX: r.left + x, clientY: r.top + y + 2 };
      if (then === 'hover') { S.hot = h; return drawLanes(); }
      c.dispatchEvent(new MouseEvent('contextmenu', at)); if (then) then(); return; } }, 0);
}
const fadeOn = (zone, near) => h => h.it === ITEMS.vox[0] && h.row.kind === 'track' && h.zone === zone && (!near || Math.abs(h.b - (h.it.b - h.it.fo)) < .06);
Object.assign(DEMOS, {
  fades: () => { fadeDemo(fadeOn('fadeOut', true)); S.msg = 'A right click on a fade: rest on a shape to see it on the item, click to choose it'; },
  fadesitem: () => { fadeDemo(h => fadeOn('body')(h) && h.b > 10, () => { const l = [...win.querySelectorAll('.menu > .mi.sub')].find(m => m.textContent.startsWith('Fade out')); if (l) { l.classList.add('fadeopen'); l.dispatchEvent(new MouseEvent('mouseenter')); } });
    S.msg = 'A right click anywhere else on the item: the same lists, under Fade in and Fade out'; },
  fadeslabel: () => { fadeDemo(fadeOn('fadeOut', true), 'hover'); S.msg = 'On the handle: how long the fade is and its shape. A double click goes to the next shape, and the Editor stays closed'; },
  fadescross: () => { fadeDemo(h => h.cut != null && h.row.t.id === 'gr' && COMP.gr[h.cut][3]); S.msg = 'A right click on a crossfade: its shapes in the same list'; },
});
const resetExtrasFades = resetExtras;
resetExtras = () => { resetExtrasFades(); FADE.peek = FADE.open = FADEX.peek = null; FADEX.i = 1; Object.assign(ITEMS.vox[0], { fi: .25, fo: .75, si: 2, so: 2 }); }; // eslint-disable-line no-func-assign
// A second press on the same fade within half a second is a double click (a pointer's press does not count its clicks)
const lanesPressBeforeFades = lanesPress; let fadePress = null;
lanesPress = (mx, my, e) => { // eslint-disable-line no-func-assign
  const h = hitLanes(mx, my), key = h.zone === 'fadeIn' || h.zone === 'fadeOut' ? h.zone : '', two = key && fadePress && fadePress.it === h.it && fadePress.key === key && e.timeStamp - fadePress.at < 500;
  fadePress = key && !two ? { it: h.it, key, at: e.timeStamp } : null;
  lanesPressBeforeFades(mx, my, two ? { detail: 2, shiftKey: e.shiftKey, metaKey: e.metaKey, altKey: e.altKey, ctrlKey: e.ctrlKey, clientX: e.clientX, clientY: e.clientY } : e);
};
