// The mock of Moody Track Strips: the header as the strip lying down. It takes a few helpers from shared.js.
// The level is a block as tall as the row at the header's right end, with the fader's handle a line down it.
// A header of one width: the channel on its first line, the chain under it in as many lines as the row's height uncovers, the
// routing on a line at the row's bottom. On a low row the fx and io buttons of the first line open the other two as lists.
'use strict';

(function strips() {
  const root = document.getElementById('sx'); if (!root) return;

  // ---------- the project of this mock ----------
  const fx = (n, o = {}) => ({ n, on: true, ...o });
  const TR = [
    { id: 'drums', name: 'Drums', c: 4, folder: true, open: true, d: 0, vol: -1, pan: 0, st: true, fx: [fx('EQ'), fx('Compressor')], sends: [], out: 'Master' },
    { id: 'kick', name: 'Kick', c: 4, d: 1, par: 'drums', vol: -3, pan: 0, fx: [fx('Gate'), fx('EQ')], sends: [], out: 'Drums', base: -8, hit: 2 },
    { id: 'snare', name: 'Snare', c: 4, d: 1, par: 'drums', vol: -4.5, pan: -8, fx: [fx('Gate'), fx('EQ'), fx('Compressor')], sends: [{ to: 'Room', lvl: -12 }], out: 'Drums', base: -9, hit: 4 },
    { id: 'oh', name: 'Overheads', c: 4, d: 1, par: 'drums', vol: -8, pan: 0, st: true, fx: [fx('EQ')], sends: [{ to: 'Room', lvl: -18 }], out: 'Drums', base: -12 },
    { id: 'bass', name: 'Bass', c: 1, d: 0, vol: -5, pan: 0, st: true, inst: true, fx: [fx('Surge XT', { inst: true }), fx('Saturator'), fx('Compressor')], sends: [], out: 'Master', base: -10 },
    { id: 'gtr', name: 'Guitars', c: 2, folder: true, open: true, d: 0, vol: -2, pan: 0, st: true, fx: [fx('EQ')], sends: [], out: 'Master' },
    { id: 'gl', name: 'Guitar Left', c: 2, d: 1, par: 'gtr', vol: -6, pan: -100, fx: [fx('Helix Native'), fx('Tuner')], sends: [{ to: 'Room', lvl: -14 }], out: 'Guitars', base: -9, auto: 'read', rows: [{ n: 'Helix Native · Snapshot', steps: [[2, 'Clean'], [6, 'Crunch'], [10, 'Big Lead'], [14, 'Clean']] }] },
    { id: 'gr', name: 'Guitar Right', c: 3, d: 1, par: 'gtr', vol: -6.5, pan: 100, fx: [fx('Helix Native'), fx('Gate')], sends: [{ to: 'Room', lvl: -14 }], out: 'Guitars', base: -9, takes: 3, lanes: false, laneC: [0, 1, 4], cuts: [2, 7, 12, 16] },
    { id: 'vox', name: 'Vocal', c: 0, d: 0, vol: -2.5, pan: 0, fx: [fx('EQ'), fx('Compressor'), fx('Saturator'), fx('Delay', { on: false }), fx('Limiter')], sends: [{ to: 'Room', lvl: -9 }], out: 'Master', base: -11, auto: 'read', input: 'in 2',
      rows: [{ n: 'Gain', gain: true, pts: [[0, -4], [4, -4], [5, 0], [8, 0], [9.5, -9], [12, -3], [15, -3], [16, -4]] }, { n: 'EQ · Low cut', lo: 20, hi: 400, pts: [[0, .3], [4, .3], [8, .55], [9.5, .2], [16, .3]] }] },
    { id: 'room', name: 'Room', c: 5, d: 0, vol: -12, pan: 0, st: true, fx: [fx('Reverb'), fx('EQ')], sends: [], out: 'Master', base: -8 },
  ];
  const MASTER = { id: 'master', name: 'Master', c: -1, d: 0, vol: 0, pan: 0, st: true, master: true, fx: [fx('EQ'), fx('Compressor')], sends: [], out: 'out 1–2' };
  const ALL = [...TR, MASTER], by = id => ALL.find(t => t.id === id);
  // items, in bars, of 16
  const IT = { kick: [[0, 16]], snare: [[0, 16]], oh: [[0, 16]], bass: [[2, 8], [8, 16]], gl: [[2, 10], [10, 16]], gr: [[2, 16]], vox: [[4, 8], [9.5, 15]], room: [] };
  const LV = {}; ALL.forEach(t => LV[t.id] = { l: -150, r: -150, pk: -150, pkT: 0, e: Math.random() });

  // ---------- the sizes: every piece has one place on a sheet of three lines; the header has one width, the height uncovers the lines ----------
  const LINE = 22, X_MSR = 121, X_FX = 190, X_IO = 225, X_PAN = 250, X_F = 272, FW = 88, W = 366, SPAN = 164, SLOT = 80, X_CHAIN = 24, PXB = 40, MASTER_H = 46;
  const SEND = 60, X_IN = 24, X_SENDS = 84, X_OUT = 204, H_CHAIN = 46, H_ROUTE = 68, COLS = 3, Y_CHAIN = 24;
  const S = { H: 46, vx: 0, auto: false, low: 24, play: true, pos: 0, sel: 'vox', pop: null, held: null, heldPan: null, msg: '', mon: false, monitor: { lvl: -6, dim: false, mono: false, swap: false, mute: false } };
  // a track's own height, dragged at its lower edge (as built), goes before the common one
  const rowH = t => t.master ? MASTER_H : t.id === 'vox' ? Math.max(t.own || S.H, S.vx) : t.own || S.H;
  const shown = () => TR.filter(t => !t.par || by(t.par).open);
  // under a track's row, as built: a row a take lane, an empty New take row, then the automation rows, each 0.7 of the track's height
  const subH = t => Math.max(14, Math.round(rowH(t) * .7));
  function entries() { const out = [];
    for (const t of shown()) { out.push({ t, kind: 'track', h: rowH(t) });
      if (t.takes && t.lanes) { for (let i = 0; i < t.takes; i++) out.push({ t, kind: 'take', i, h: subH(t) }); out.push({ t, kind: 'new', h: subH(t) }); }
      if (t.shown && t.rows) t.rows.forEach((r, i) => out.push({ t, kind: 'auto', i, h: subH(t) })); }
    return out; }
  // an automation row's value at a time: in the control's own units for the head, and from 0 to 1 for the plot
  function valAt(r, pos) { if (r.steps) { let s = r.steps[0]; for (const x of r.steps) if (x[0] <= pos) s = x; return s[1]; }
    const p = r.pts; for (let i = 1; i < p.length; i++) if (pos <= p[i][0]) { const [a, va] = p[i - 1], [b, vb] = p[i]; return va + (vb - va) * (pos - a) / ((b - a) || 1); } return p[p.length - 1][1]; }
  const plotY = (r, v) => r.gain ? dbToPos(v) : v, valText = (r, v) => r.steps ? v : r.gain ? dbText(v) + ' dB' : Math.round(r.lo * (r.hi / r.lo) ** v) + ' Hz';

  // ---------- pieces ----------
  const dot = on => `<i class="sxdot ${on ? '' : 'off'}" data-k="bypass"></i>`;
  const slot = (t, f, i, cls = '') => `<span class="sxslot ${f.on ? '' : 'off'} ${t.fxoff && !f.inst ? 'alloff' : ''} ${f.inst ? 'inst' : ''} ${cls}" data-k="slot" data-t="${t.id}" data-i="${i}">${f.inst ? ic('instrument', 's12') : dot(f.on)}<b>${esc(f.n)}</b>${f.n === 'Compressor' || f.n === 'Gate' ? `<u data-gr="${t.id}:${i}"></u>` : ''}${f.n === 'EQ' ? '<svg class="sxeq" viewBox="0 0 40 12" preserveAspectRatio="none"><path d="M0 11 C4 11 5 6 8 6 S14 3.5 18 6 24 9.5 28 6.5 34 3.5 40 3.5"/></svg>' : ''}</span>`;
  const sendBar = (t, s, i, cls = '') => `<span class="sxsend ${cls}" data-k="send" data-t="${t.id}" data-i="${i}"><i style="width:${(dbToPos(s.lvl) * 100).toFixed(1)}%"></i><b>→ ${esc(s.to)}</b></span>`;
  const outChip = t => `<span class="chip q sxout" data-k="out" data-t="${t.id}">→ <span>${esc(t.out)}</span></span>`;
  // the pan is the knob alone; its value is written beside it only while it is held
  const knob = t => t.master ? '' : `<span class="knob sxk ${Math.abs(t.pan) < 1 ? 'q' : ''} ${S.heldPan === t.id ? 'held' : ''}" data-k="pan" data-t="${t.id}"><svg viewBox="1.5 1.5 17 17">${knobInner(t.pan)}</svg>${S.heldPan === t.id ? `<b>${panText(t.pan)}</b>` : ''}</span>`;
  // the level is a block as tall as the row, at the header's right end: a bar a channel, and the fader's handle a line down the whole of it
  function faderHTML(t, w, hh) {
    const p = dbToPos(t.vol), held = S.held === t.id;
    return `<span class="sxf ${held ? 'held' : ''} ${t.mute ? 'muted' : ''}" data-k="fader" data-t="${t.id}" style="left:${X_F}px;top:3px;width:${w}px;height:${hh}px">
      <span class="sxbars ${t.st ? 'st' : ''}" style="--fw:${w}px;--hotx:${(dbToPos(-6) * w).toFixed(1)}px"><i data-ml="${t.id}"></i>${t.st ? `<i data-mr="${t.id}"></i>` : ''}<s data-pk="${t.id}"></s></span>
      <em style="left:${(dbToPos(0) * w).toFixed(1)}px"></em><span class="sxhandle" data-hd="${t.id}" style="left:${(p * w - 1).toFixed(1)}px"></span><b>${dbText(t.vol)}</b></span>`;
  }

  // the two doors of a low row: fx (the list of the chain, and a switch for the whole of it) and io (in, sends, out)
  const fxBtn = t => `<span class="sxfxb ${t.fx.length ? 'has' : ''} ${t.fxoff ? 'off' : ''} ${S.pop && S.pop.kind === 'fx' && S.pop.t === t.id ? 'on' : ''} ${S.drop && S.drop.end && S.drop.t === t.id ? 'drop' : ''}"><span data-k="fxbtn" data-t="${t.id}">fx</span><i data-k="fxall" data-t="${t.id}"></i></span>`;
  const ioBtn = t => `<span class="tb io ${t.sends.length ? 'has' : ''} ${t.arm && t.input ? 'armed' : ''} ${S.pop && S.pop.kind === 'io' && S.pop.t === t.id ? 'on' : ''}" data-k="iobtn" data-t="${t.id}">io</span>`;

  // how far the height uncovers a line of the chain and the routing's line: each fades in over the last points of the height it needs.
  // The chain's first line needs 46; the routing 68, at the bottom; every further line of the chain 22 more, above the routing
  const chainOp = (h, k) => clamp((h - (k ? LINE : 0) - (Y_CHAIN + k * LINE) - 12) / 10, 0, 1), routeOp = h => clamp((h - 62) / 6, 0, 1);
  const chainLines = h => { let n = 0; while (chainOp(h, n) > .5) n++; return n; };

  // ---------- one row: the sheet, as far as the height h uncovers it ----------
  function headerHTML(t, h) {
    const out = [], lineY = k => 2 + k * LINE;
    const op = k => k ? clamp((h - lineY(k) - 12) / 10, 0, 1) : 1; // a line fades in, in its place, over the last 10 points of the height it needs
    const P = (x, k, html, o1 = 1, w = null, cls = '', y = null) => { const o = o1 * (y == null ? op(k) : 1); if (o > .01 && html) out.push(`<span class="sxp ${cls}" style="left:${x.toFixed(1)}px;top:${(y == null ? lineY(k) : y) + 2}px;${w ? `width:${w}px;` : ''}${o < 1 ? `opacity:${o.toFixed(2)}` : ''}">${html}</span>`); };
    const colr = t.master ? 'var(--dim)' : `var(--t${t.c})`;
    out.push(`<i class="sxbar" style="left:${t.d * 10}px;background:${colr}"></i>`);
    // the first line: the channel, and the two doors
    const nx = 10 + t.d * 10 + (t.folder ? 14 : 2);
    if (t.folder) P(8 + t.d * 10, 0, `<span class="sxfold" data-k="fold" data-t="${t.id}">${ic(t.open ? 'fdown' : 'right', 's12')}</span>`);
    P(nx, 0, `<span class="sxname" data-k="name" data-t="${t.id}">${esc(t.name)}</span>`, 1, X_MSR - 4 - nx);
    P(X_MSR, 0, `<span class="tb m ${t.mute ? 'on' : ''}" data-k="mute" data-t="${t.id}">M</span>`);
    if (!t.master) { P(X_MSR + 22, 0, `<span class="tb s ${t.solo ? 'on' : ''}" data-k="solo" data-t="${t.id}">S</span>`); if (!t.folder) P(X_MSR + 44, 0, `<span class="tb r ${t.arm ? 'on' : ''}" data-k="arm" data-t="${t.id}">R</span>`); }
    P(X_FX, 0, fxBtn(t));
    P(X_IO, 0, ioBtn(t));
    P(X_PAN, 0, knob(t));
    out.push(faderHTML(t, FW, h - 6));
    // the chain, left of the level: three places a line from under the name, and a line more for each 22 points the row has to spare.
    // On a track with takes or automation the third place of the first line is theirs. An fx's place follows from its number alone
    const cop = k => chainOp(h, k), riders = t.takes || t.auto, place = i => riders && i >= COLS - 1 ? i + 1 : i, lineOf = i => Math.floor(place(i) / COLS), px = i => X_CHAIN + (place(i) % COLS) * SLOT;
    const vis = t.fx.map((f, i) => i).filter(i => cop(lineOf(i)) > .5), more = t.fx.length - vis.length, last = more && vis.length ? vis[vis.length - 1] : -1;
    t.fx.forEach((f, i) => P(px(i), 0, slot(t, f, i), cop(lineOf(i)), i === last ? SLOT - 30 : SLOT - 2, '', Y_CHAIN + lineOf(i) * LINE));
    if (last >= 0) P(px(last) + SLOT - 28, 0, `<span class="chip sxmore" data-k="fxbtn" data-t="${t.id}">+${more}</span>`, 1, null, '', Y_CHAIN + lineOf(last) * LINE); // the last slot in sight makes room for the count of those the height covers
    const na = t.fx.length; P(px(na), 0, `<span class="chip quiet sxadd" data-k="add" data-t="${t.id}">+</span>`, cop(lineOf(na)), null, '', Y_CHAIN + lineOf(na) * LINE);
    if (S.drop && S.drop.t === t.id && !S.drop.end && !S.drop.pop) P(px(S.drop.i) - 3, 0, '<i class="sxmark"></i>', 1, null, '', Y_CHAIN + lineOf(S.drop.i) * LINE);
    let xr = X_CHAIN + (COLS - 1) * SLOT;
    // the automation's control has two halves, as fx has: the triangle shows and hides this track's rows, the word steps the mode
    if (t.auto) { P(xr, 1, `<span class="sxab ${t.shown ? 'on' : ''} ${t.auto === 'off' ? 'off' : ''}"><i data-k="arows" data-t="${t.id}">${ic(t.shown ? 'fdown' : 'right', 's12')}</i><span data-k="auto" data-t="${t.id}">${t.auto}</span></span>`); xr += 48; }
    if (t.takes) P(xr, 1, `<span class="tb lanes ${t.lanes ? 'on' : ''}" data-k="takes" data-t="${t.id}">${ic(t.lanes ? 'fdown' : 'right', 's12')}<span class="cnt">${t.takes}</span></span>`);
    // the routing, on a line that keeps to the row's bottom, in the order the sound takes: the input, the sends, where it goes
    const ro = routeOp(h), ry = h - LINE - 1;
    if (t.input) P(X_IN, 0, `<span class="chip ${t.arm ? 'sxin' : 'q'}" data-k="input" data-t="${t.id}">${esc(t.input)}</span>`, ro, null, '', ry);
    if (!t.master) { t.sends.slice(0, 2).forEach((s, i) => P(X_SENDS + i * SEND, 0, sendBar(t, s, i), ro, SEND - 4, '', ry));
      if (t.sends.length < 2) P(X_SENDS + t.sends.length * SEND, 0, `<span class="chip quiet sxadd" data-k="addsend" data-t="${t.id}">+</span>`, ro, null, '', ry);
      else if (t.sends.length > 2) P(X_SENDS + 2 * SEND, 0, `<span class="chip sxmore" data-k="iobtn" data-t="${t.id}">+${t.sends.length - 2}</span>`, ro, null, '', ry); }
    P(X_OUT, 0, outChip(t), ro, null, '', ry);
    return out.join('');
  }
  function wave(t, a, b, i) { const r = rng(t.id.charCodeAt(0) * 7 + i * 13 + t.id.length), w = (b - a) * PXB, N = Math.round(w / 3); let d = '';
    for (let k = 0; k < N; k++) { const env = t.hit ? Math.max(.08, 1 - ((k / N * (b - a) * t.hit) % 1) * 3) : .45 + .4 * Math.sin(k * .21 + i) * Math.sin(k * .043); const v = Math.max(.04, env * (.55 + .45 * r())) * 46; d += `M${(k / N * 100).toFixed(2)} ${(50 - v).toFixed(1)}V${(50 + v).toFixed(1)}`; }
    return `<svg viewBox="0 0 100 100" preserveAspectRatio="none"><path d="${d}"/></svg>`; }
  function itemsHTML(t, h) {
    return (IT[t.id] || []).map(([a, b], i) => `<span class="sxitem" style="left:${a * PXB}px;width:${(b - a) * PXB - 1}px;--c:var(--t${t.c})">${h >= 34 ? `<b>${esc(t.name)}</b>` : ''}${wave(t, a, b, i)}</span>`).join('');
  }
  // a row under a track's: its head keeps to the header's columns (the name's, S's, the fader's), its lane is the take or the curve
  function subHTML(e, y) {
    const t = e.t, nx = 22 + t.d * 10, mid = 'top:50%;transform:translateY(-50%)'; let head = `<i class="sxbar" style="left:${t.d * 10}px;background:var(--t${t.c});opacity:.45"></i>`, lane = '';
    if (e.kind === 'take') { const c = t.laneC[e.i], [a, b] = IT[t.id][0], la = t.cuts[e.i], lb = t.cuts[e.i + 1], w = (b - a) * PXB;
      head += `<span class="sxsub" style="left:${nx}px;width:${X_MSR + 14 - nx}px;--c:var(--t${c})"><i class="sw"></i><span>Take ${e.i + 1}</span></span><span class="tb s ${t.heard === e.i ? 'on' : ''}" data-k="lanesolo" data-t="${t.id}" data-i="${e.i}" style="position:absolute;left:${X_MSR + 22}px;${mid}">S</span>`;
      lane = `<span class="sxitem faint" style="left:${a * PXB}px;width:${w - 1}px;--c:var(--t${c})">${wave(t, a, b, e.i + 3)}</span><span class="sxitem lit" style="left:${la * PXB}px;width:${(lb - la) * PXB - 1}px;--c:var(--t${c})"><span style="position:absolute;top:0;bottom:0;left:${-(la - a) * PXB}px;width:${w}px">${wave(t, a, b, e.i + 3)}</span></span>`; }
    else if (e.kind === 'new') head += `<span class="sxsub quiet" style="left:${nx}px">New take</span>`;
    else { const r = t.rows[e.i], off = t.auto === 'off';
      head += `<span class="sxsub" style="left:${nx}px;width:${X_FX - 6 - nx}px"><span>${esc(r.n)}</span></span><span class="sxsub val" data-avt="${t.id}:${e.i}" style="right:${W - X_F + 8}px"></span>${r.steps ? '' : `<span class="sxav ${r.gain ? 'db' : ''}" data-av="${t.id}:${e.i}" style="left:${X_F}px;width:${FW}px;--c:var(--t${t.c})"><i></i></span>`}`;
      lane = r.steps ? r.steps.map((s, k) => { const b = r.steps[k + 1] ? r.steps[k + 1][0] : 16; return `<span class="sxstep" style="left:${s[0] * PXB}px;width:${(b - s[0]) * PXB - 2}px;--c:var(--t${t.c})">${esc(s[1])}</span>`; }).join('')
        : `<svg class="sxa ${off ? 'off' : ''}" viewBox="0 0 640 100" preserveAspectRatio="none" style="--c:var(--t${t.c})"><path d="${r.pts.map(([x, v], k) => `${k ? 'L' : 'M'}${x * PXB} ${(12 + (1 - plotY(r, v)) * 76).toFixed(1)}`).join('')}"/></svg>` + r.pts.slice(1, -1).map(([x, v]) => `<i class="sxpt" style="left:${x * PXB}px;top:${(12 + (1 - plotY(r, v)) * 76).toFixed(1)}%;--c:var(--t${t.c})"></i>`).join(''); }
    return `<div class="sxrow sub ${S.sel === t.id ? 'sel' : ''}" style="top:${y}px;height:${e.h}px"><div class="sxl" style="left:${W}px">${lane}</div><div class="sxh" style="width:${W}px">${head}</div></div>`;
  }
  const ITEMS = {}; // an item's waveform is drawn once
  function rowHTML(t, y, h) {
    const key = t.id + (h >= 34);
    ITEMS[key] = ITEMS[key] || itemsHTML(t, h);
    return `<div class="sxrow ${S.sel === t.id ? 'sel' : ''} ${t.master ? 'master' : ''}" data-row="${t.id}" style="top:${y}px;height:${h}px">
      <div class="sxl" style="left:${W}px">${ITEMS[key]}</div>
      <div class="sxh" style="width:${W}px">${headerHTML(t, h)}${t.master ? '' : `<i class="sxgrip ${drag && drag.kind === 'grip' && drag.t === t ? 'on' : ''}" data-k="grip" data-t="${t.id}"></i>`}</div></div>`;
  }
  // a door's list: the chain, a line an fx, or the routing. It lies over the rows as a menu does, and no row changes
  function popRender() {
    let pop = root.querySelector('.sxpop'); if (!pop) { pop = document.createElement('div'); pop.className = 'sxpop'; pop.hidden = true; root.appendChild(pop); }
    const t = S.pop && by(S.pop.t), a = t && root.querySelector(`[data-row="${t.id}"] [data-k="${S.pop.kind === 'fx' ? 'fxbtn' : 'iobtn'}"]`);
    if (!a) { S.pop = null; pop.hidden = true; return; }
    const mark = i => S.drop && S.drop.pop && S.drop.i === i ? '<i class="sxmark"></i>' : '';
    pop.innerHTML = S.pop.kind === 'fx'
      ? `<b>${esc(t.name)} · fx</b>${t.fx.map((f, i) => mark(i) + slot(t, f, i, 'wide')).join('')}${mark(t.fx.length)}<span class="chip quiet sxadd" data-k="add" data-t="${t.id}">+ Add fx</span>`
      : `<b>${esc(t.name)} · routing</b>${t.input ? `<div class="r"><small>In</small><span class="chip ${t.arm ? 'sxin' : 'q'}" data-k="input" data-t="${t.id}">${esc(t.input)}</span></div>` : ''}
        ${t.master ? '' : `<div class="r"><small>Sends</small><div class="c">${t.sends.map((s, i) => sendBar(t, s, i, 'big')).join('')}<span class="chip quiet sxadd" data-k="addsend" data-t="${t.id}">+ Add a send</span></div></div>`}
        <div class="r"><small>Out</small>${outChip(t)}</div>`;
    pop.hidden = false;
    const rr = root.getBoundingClientRect(), ar = a.getBoundingClientRect(); let top = ar.bottom - rr.top + 4; if (top + pop.offsetHeight > rr.height - 4) top = ar.top - rr.top - pop.offsetHeight - 4;
    pop.style.left = (ar.left - rr.left - 8) + 'px'; pop.style.top = top + 'px';
  }

  // ---------- the whole mock ----------
  function render() {
    const fw = FW;
    const tick = (db, lbl) => `<i style="left:${(X_F + dbToPos(db) * fw).toFixed(1)}px" class="${db === 0 ? 'z' : ''}"></i>${lbl && (db === 0 || db === -24) ? `<b style="left:${(X_F + dbToPos(db) * fw).toFixed(1)}px">${lbl}</b>` : ''}`;
    const bars = Array.from({ length: 17 }, (_, i) => `<b style="left:${i * PXB + 4}px">${i + 1}</b>`).join('');
    root.querySelector('.sxhead').innerHTML = `<div class="sxcorner" style="width:${W}px">${tick(-48)}${tick(-24, '24')}${tick(-12, '12')}${tick(-6, '6')}${tick(0, '0')}${tick(6, '6')}</div><div class="sxruler" style="left:${W}px">${bars}</div>`;
    let y = 0; const rows = entries().map(e => { const s = e.kind === 'track' ? rowHTML(e.t, y, e.h) : subHTML(e, y); y += e.h; return s; }).join('');
    const x0 = X_F + dbToPos(0) * fw, held = S.held && by(S.held);
    root.querySelector('.sxin').style.height = y + 'px';
    root.querySelector('.sxin').innerHTML = rows + `<i class="sxzero ${held ? 'on' : ''}" style="left:${x0.toFixed(1)}px"></i>${held ? `<i class="sxheld" style="left:${(X_F + dbToPos(held.vol) * fw).toFixed(1)}px"></i>` : ''}<i class="sxplay" style="left:${Math.round(W + S.pos * PXB)}px"></i>`;
    root.querySelector('.sxmaster').style.height = MASTER_H + 'px';
    root.querySelector('.sxmaster').innerHTML = rowHTML(MASTER, 0, MASTER_H) + `<i class="sxzero ${held ? 'on' : ''}" style="left:${x0.toFixed(1)}px"></i>${held ? `<i class="sxheld" style="left:${(X_F + dbToPos(held.vol) * fw).toFixed(1)}px"></i>` : ''}`;
    const top = root.querySelector('.sxtop'), tall = S.H >= H_ROUTE - 1, m = S.monitor;
    top.innerHTML = `<span class="sxb ${tall ? 'on' : ''}" data-k="mixh" title="Mix height">${ic('mixer')}<span>Mix height</span><kbd>⌘1</kbd></span>
      <span class="sxb ${S.play ? 'on' : ''}" data-k="play">${ic(S.play ? 'stop' : 'play')}</span>
      <span class="sxmsg">${esc(S.msg)}</span>
      <span class="sxb sxmonb ${S.mon ? 'on' : ''}" data-k="mon">${ic('speaker')}<span class="mono">${m.mute ? 'muted' : dbText(m.lvl - (m.dim ? 20 : 0))}</span>${m.dim ? '<span class="sxtag">dim</span>' : ''}${m.mono ? '<span class="sxtag">mono</span>' : ''}</span>`;
    const pop = root.querySelector('.sxmon');
    pop.hidden = !S.mon;
    if (S.mon) pop.innerHTML = `<b>Monitor</b><div class="r">${['dim', 'mono', 'swap', 'mute'].map(k => `<span class="tb w ${m[k] ? 'on' : ''}" data-k="monb" data-v="${k}">${k[0].toUpperCase() + k.slice(1)}</span>`).join('')}</div>
      <span class="sxsend big" data-k="monlvl"><i style="width:${(dbToPos(m.lvl) * 100).toFixed(1)}%"></i><b>Level ${dbText(m.lvl)} dB</b></span>
      <div class="r"><span class="sxslot wide">${dot(true)}<b>Room correction</b></span><span class="chip quiet">+</span></div><small>This machine's, not the project's: no undo step, as built.</small>`;
    document.querySelectorAll('[data-sxh]').forEach(b => b.classList.toggle('on', +b.dataset.sxh === S.H));
    const sl = document.getElementById('sxHeight'); if (sl && +sl.value !== S.H) sl.value = S.H;
    const ho = document.getElementById('sxHeightOut'); if (ho) ho.textContent = Math.round(S.H) + ' pt';
    document.querySelectorAll('[data-sxa="tall"]').forEach(b => b.classList.toggle('on', S.vx > S.H));
    document.querySelectorAll('[data-sxa="takes"]').forEach(b => b.classList.toggle('on', !!by('gr').lanes));
    S.auto = TR.some(t => t.rows && t.shown); document.querySelectorAll('[data-sxa="auto"]').forEach(b => b.classList.toggle('on', S.auto));
    popRender();
    meters(0);
  }
  const say = m => { S.msg = m; };

  // ---------- gliding: the rows' height ----------
  const tweens = {};
  function glide(key, to, ms = 190, done) { const from = S[key], t0 = performance.now(); tweens[key] = { from, to, t0, ms, done }; }
  function stepTweens(now) { let any = false;
    for (const k in tweens) { const w = tweens[k], u = clamp((now - w.t0) / w.ms, 0, 1), e = 1 - (1 - u) ** 3; S[k] = w.from + (w.to - w.from) * e; any = true; if (u >= 1) { S[k] = w.to; delete tweens[k]; if (w.done) w.done(); } }
    return any; }
  const setH = (to, ms = 260) => { S.pop = null; delete tweens.H; glide('H', to, ms, () => { S.H = Math.round(S.H); }); };

  // ---------- levels ----------
  const sum = (...d) => { const p = d.reduce((a, x) => a + 10 ** (x / 10), 0); return p > 0 ? 10 * Math.log10(p) : -150; };
  function meters(dt) {
    // a track that reads its automation: the fader's handle follows the Gain row
    if (S.play) for (const t of TR) if (t.rows && t.auto !== 'off' && S.held !== t.id) { const g = t.rows.find(r => r.gain); if (g) t.vol = Math.round(valAt(g, S.pos) * 10) / 10; }
    const anySolo = TR.some(t => t.solo), soloed = t => t.solo || (t.par && by(t.par).solo) || (t.folder && TR.some(c => c.par === t.id && c.solo));
    const raw = {};
    for (const t of TR) if (!t.folder) { const L = LV[t.id], has = S.play && (t.id === 'room' || (IT[t.id] || []).some(([a, b]) => S.pos >= a && S.pos < b));
      if (dt) { const ph = t.hit ? Math.max(0, 1 - ((S.pos * t.hit) % 1) * 2.4) : null; L.e += (Math.random() - .5) * dt * 9; L.e = clamp(L.e, 0, 1); L.x = has ? t.base + (ph != null ? -26 * (1 - ph) : -7 * L.e) : -150; }
      const silent = t.mute || (anySolo && !soloed(t)) || (t.par && by(t.par).mute);
      raw[t.id] = silent || L.x == null ? -150 : L.x + t.vol; }
    raw.room = TR.find(t => t.id === 'room').mute || (anySolo && !soloed(by('room'))) ? -150 : sum(...TR.filter(t => t.sends.length && raw[t.id] > -150).map(t => raw[t.id] + t.sends[0].lvl)) + by('room').vol + 8;
    for (const t of TR) if (t.folder) raw[t.id] = t.mute ? -150 : sum(...TR.filter(c => c.par === t.id).map(c => raw[c.id])) + t.vol;
    raw.master = MASTER.mute ? -150 : sum(...TR.filter(t => !t.par).map(t => raw[t.id])) + MASTER.vol - 3;
    const now = performance.now(), fw = FW;
    for (const t of ALL) { const L = LV[t.id], target = raw[t.id], pl = t.st ? clamp(t.pan, -100, 100) / 100 : 0, wob = t.st ? Math.sin(now / 300 + t.id.length) * 1.2 : 0;
      const tl = target + wob + (pl > 0 ? -12 * pl : 0), tr = target - wob + (pl < 0 ? 12 * pl : 0);
      if (dt) { L.l = tl > L.l ? tl : Math.max(tl, L.l - dt * 38); L.r = tr > L.r ? tr : Math.max(tr, L.r - dt * 38); const top = Math.max(L.l, L.r); if (top >= L.pk || now - L.pkT > 1400) { L.pk = top; L.pkT = now; } } }
    root.querySelectorAll('[data-ml]').forEach(el => { el.style.width = (dbToPos(LV[el.dataset.ml].l) * fw).toFixed(1) + 'px'; });
    root.querySelectorAll('[data-mr]').forEach(el => { el.style.width = (dbToPos(LV[el.dataset.mr].r) * fw).toFixed(1) + 'px'; });
    root.querySelectorAll('[data-pk]').forEach(el => { const p = LV[el.dataset.pk].pk; el.style.left = (dbToPos(p) * fw).toFixed(1) + 'px'; el.style.opacity = p > -60 ? 1 : 0; el.classList.toggle('hot', p > -6); });
    root.querySelectorAll('[data-hd]').forEach(el => { const tt = by(el.dataset.hd); el.style.left = (dbToPos(tt.vol) * fw - 1).toFixed(1) + 'px'; if (el.nextElementSibling) el.nextElementSibling.textContent = dbText(tt.vol); });
    root.querySelectorAll('[data-avt]').forEach(el => { const [id, i] = el.dataset.avt.split(':'), r = by(id).rows[+i]; el.textContent = valText(r, valAt(r, S.pos)); });
    root.querySelectorAll('[data-av]').forEach(el => { const [id, i] = el.dataset.av.split(':'), r = by(id).rows[+i], p = plotY(r, valAt(r, S.pos)); if (r.gain) el.firstChild.style.left = (p * fw - 1).toFixed(1) + 'px'; else el.firstChild.style.width = (p * 100).toFixed(1) + '%'; });
    root.querySelectorAll('[data-gr]').forEach(el => { const [id] = el.dataset.gr.split(':'), l = Math.max(LV[id].l, LV[id].r); el.style.width = clamp((l + 22) * 4, 0, 100) + '%'; });
  }
  let seen = true, last = 0;
  new IntersectionObserver(es => { seen = es[es.length - 1].isIntersecting; }).observe(root);
  function frame(now) {
    const dt = Math.min(.05, (now - last) / 1000 || 0); last = now;
    if (seen) { if (S.play) S.pos = (S.pos + dt * .5) % 16;
      if (stepTweens(now) || drag) render(); else { const ph = root.querySelector('.sxplay'); if (ph) ph.style.left = Math.round(W + S.pos * PXB) + 'px'; meters(dt); } }
    requestAnimationFrame(frame);
  }

  // ---------- the pointer ----------
  let drag = null;
  const openPop = (kind, id) => { S.pop = S.pop && S.pop.kind === kind && S.pop.t === id ? null : { kind, t: id }; };
  let lastGrip = { t: null, at: 0 };
  // ⌥⌘ and the wheel: the common height, about the row under the pointer; a height of a track's own scales with it (as built)
  root.addEventListener('wheel', e => {
    if (!(e.altKey && (e.metaKey || e.ctrlKey))) return; e.preventDefault();
    const to = clamp(S.H * Math.exp(-e.deltaY * .003), 24, 260), f = to / S.H; if (f === 1) return;
    const rows = root.querySelector('.sxrows'), py = e.clientY - rows.getBoundingClientRect().top; let yy = py + rows.scrollTop, n = 0, fr = 0; const en = entries();
    for (; n < en.length; n++) { if (yy < en[n].h) { fr = yy / en[n].h; break; } yy -= en[n].h; }
    S.pop = null; delete tweens.H; S.H = to; for (const t of TR) if (t.own) t.own = clamp(t.own * f, 24, 520);
    say(`The common height: ${Math.round(S.H)} points`); render();
    const e2 = entries(); let y2 = 0; for (let i = 0; i < Math.min(n, e2.length); i++) y2 += e2[i].h; if (n < e2.length) rows.scrollTop = y2 + fr * e2[n].h - py;
  }, { passive: false });
  root.addEventListener('pointerdown', e => {
    if (e.button) return; root.focus({ preventScroll: true });
    const el = e.target.closest('[data-k]'), k = el && el.dataset.k, t = el && el.dataset.t && by(el.dataset.t), x = e.clientX, y = e.clientY;
    if (S.mon && !e.target.closest('.sxmon') && k !== 'mon') S.mon = false;
    if (S.pop && !e.target.closest('.sxpop') && k !== 'fxbtn' && k !== 'iobtn') S.pop = null;
    if (!k) { const r = e.target.closest('[data-row]'); if (r && e.target.closest('.sxh')) { S.sel = r.dataset.row; } return render(); }
    e.preventDefault();
    const tog = (key, what) => { t[key] = !t[key]; say(`${what} ${t.name}: ${t[key] ? 'on' : 'off'}`); };
    if (k === 'mute') tog('mute', 'Mute'); else if (k === 'solo') tog('solo', 'Solo'); else if (k === 'arm') { tog('arm', 'Arm'); if (t.arm && t.input) say(`${t.name} is armed: its input is lit on the bottom line, and io on a low row`); }
    else if (k === 'fold') { t.open = !t.open; }
    else if (k === 'grip') { const now = performance.now(); S.pop = null;
      if (lastGrip.t === t && now - lastGrip.at < 500) { delete t.own; lastGrip.t = null; say(`${t.name} is back at the common height, ${Math.round(S.H)} points`); }
      else { lastGrip = { t, at: now }; drag = { kind: 'grip', t, y: e.clientY, h0: rowH(t), own0: t.own }; } }
    else if (k === 'name') { S.sel = t.id; }
    else if (k === 'fader') { S.sel = t.id; if (e.detail >= 2) { t.vol = 0; say(`${t.name} at 0.0 dB`); } else { drag = { kind: 'fader', t, x, p0: dbToPos(t.vol) }; S.held = t.id; } }
    else if (k === 'pan') { if (e.detail >= 2) t.pan = 0; else { drag = { kind: 'pan', t, x, y, p0: t.pan }; S.heldPan = t.id; } }
    else if (k === 'send') { drag = { kind: 'send', s: t.sends[+el.dataset.i], t, x, p0: dbToPos(t.sends[+el.dataset.i].lvl) }; }
    else if (k === 'bypass') { const s = e.target.closest('[data-k="slot"]'); if (s && s.dataset.t) { const tt = by(s.dataset.t), f = tt.fx[+s.dataset.i]; f.on = !f.on; say(`${f.n} on ${tt.name}: ${f.on ? 'working' : 'bypassed'}`); } }
    else if (k === 'slot' && t) { drag = { kind: 'slot', t, i: +el.dataset.i, x, y, moved: false }; }
    else if (k === 'fxbtn') { openPop('fx', t.id); if (S.pop) say(`The chain of ${t.name}, as a list: every height has it, a low row needs it`); }
    else if (k === 'iobtn') { openPop('io', t.id); if (S.pop) say(`The routing of ${t.name}: its input, its sends, where it goes`); }
    else if (k === 'fxall') { t.fxoff = !t.fxoff; say(`All fx of ${t.name}: ${t.fxoff ? 'bypassed' : 'working'}`); }
    else if (k === 'add') say(`Add fx to ${t.name}: asks in the palette, as everywhere`);
    else if (k === 'addsend') say(`Add a send from ${t.name}: asks in the palette where to`);
    else if (k === 'out') say(`Where ${t.name} goes: asks in the palette`);
    else if (k === 'input') say(`The input of ${t.name}: the menu of inputs`);
    else if (k === 'auto') { const m = ['off', 'read', 'touch', 'latch']; t.auto = m[(m.indexOf(t.auto) + 1) % 4]; say(`${t.name} ${t.auto === 'off' ? 'plays no automation' : t.auto + 's its automation'}: a click steps through off, read, touch, latch, as built`); }
    else if (k === 'arows') { t.shown = !t.shown; say(t.shown ? `The automation rows of ${t.name}, under its row. A shows and hides those of every track, as built` : ''); }
    else if (k === 'takes') { t.lanes = !t.lanes; say(t.lanes ? `The take lanes of ${t.name}, under its row: each lane's S is in the S column` : ''); }
    else if (k === 'lanesolo') { t.heard = t.heard === +el.dataset.i ? null : +el.dataset.i; say(t.heard == null ? '' : `Take ${t.heard + 1} of ${t.name}, heard alone`); }
    else if (k === 'mixh') { if (S.H >= H_ROUTE - 1) setH(S.low, 190); else { S.low = S.H; setH(H_ROUTE, 190); } }
    else if (k === 'play') { S.play = !S.play; }
    else if (k === 'mon') { S.mon = !S.mon; }
    else if (k === 'monb') { S.monitor[el.dataset.v] = !S.monitor[el.dataset.v]; }
    else if (k === 'monlvl') { drag = { kind: 'monlvl', x, p0: dbToPos(S.monitor.lvl) }; }
    render();
  });
  window.addEventListener('pointermove', e => {
    if (!drag) return; const dx = e.clientX - drag.x, fine = e.shiftKey ? .2 : 1;
    if (drag.kind === 'fader') { drag.t.vol = Math.round(posToDb(clamp(drag.p0 + dx * fine / SPAN, 0, 1)) * 10) / 10; if (drag.t.vol < -100) drag.t.vol = -150; say(`${drag.t.name} ${dbText(drag.t.vol)} dB: the line down the column is where it stands`); }
    else if (drag.kind === 'pan') { drag.t.pan = Math.round(clamp(drag.p0 + (dx - (e.clientY - drag.y)) * fine / 52 * 200, -100, 100)); }
    else if (drag.kind === 'send') { drag.s.lvl = Math.round(posToDb(clamp(drag.p0 + dx * fine / 100, 0, 1))); if (drag.s.lvl < -100) drag.s.lvl = -150; say(`${drag.t.name} to ${drag.s.to}: ${dbText(drag.s.lvl)} dB`); }
    else if (drag.kind === 'grip') { const v = Math.round(clamp(drag.h0 + e.clientY - drag.y, 24, 520)), t = drag.t;
      if (Math.abs(v - S.H) <= 2) delete t.own; else t.own = v;
      say(`${t.name}: ${t.own ? t.own + ' points, a height of its own' : Math.round(S.H) + ' points, the common height'}. A double click on the edge gives the common height back, as built`); }
    else if (drag.kind === 'monlvl') { S.monitor.lvl = Math.round(posToDb(clamp(drag.p0 + dx * fine / 160, 0, 1)) * 2) / 2; }
    else if (drag.kind === 'slot') {
      if (!drag.moved && Math.hypot(dx, e.clientY - drag.y) > 4 && !drag.t.fx[drag.i].inst) { drag.moved = true;
        const g = document.createElement('span'); g.className = 'sxghost'; g.innerHTML = `<i class="sxdot"></i><b>${esc(drag.t.fx[drag.i].n)}</b><small></small>`; document.body.appendChild(g); drag.g = g; }
      if (drag.moved) { drag.g.style.left = (e.clientX + 8) + 'px'; drag.g.style.top = (e.clientY + 10) + 'px'; drag.g.querySelector('small').textContent = e.altKey ? ' copy' : '';
        // over the list: a place in it. Else the row under the pointer: a place in its chain where the chain is in sight, the end of it on a low row
        const pop = root.querySelector('.sxpop'), pr = pop && !pop.hidden && S.pop && S.pop.kind === 'fx' && pop.getBoundingClientRect(), name = drag.t.fx[drag.i].n;
        S.drop = null;
        if (pr && e.clientX >= pr.left && e.clientX < pr.right && e.clientY >= pr.top && e.clientY < pr.bottom) { const tt = by(S.pop.t); let i = 0;
          pop.querySelectorAll('[data-k="slot"]').forEach(el => { const r = el.getBoundingClientRect(); if (e.clientY > r.top + r.height / 2) i++; }); if (tt.fx[0] && tt.fx[0].inst) i = Math.max(1, i);
          S.drop = { t: tt.id, i, pop: true }; say(`${e.altKey ? 'Copy' : 'Move'} ${name} to ${tt.name}, place ${i + 1} of its chain. ⌥ copies`); }
        else { const rows = root.querySelector('.sxrows'), rr = rows.getBoundingClientRect(), mr = root.querySelector('.sxmaster').getBoundingClientRect(); let tt = null;
          if (e.clientY >= mr.top && e.clientY < mr.bottom) tt = MASTER; else if (e.clientY >= rr.top && e.clientY < rr.bottom) { let yy = e.clientY - rr.top + rows.scrollTop; for (const en of entries()) { yy -= en.h; if (yy < 0) { tt = en.kind === 'track' ? en.t : null; break; } } }
          if (tt && rowH(tt) >= H_CHAIN) { const px = e.clientX - root.getBoundingClientRect().left, top = root.querySelector(`[data-row="${tt.id}"]`).getBoundingClientRect().top, n = tt.fx.length;
            const line = clamp(Math.floor((e.clientY - top - Y_CHAIN) / LINE), 0, chainLines(rowH(tt)) - 1), col = clamp(Math.round((px - X_CHAIN) / SLOT), 0, COLS), pl = line * COLS + col; let i = Math.min((tt.takes || tt.auto) && pl >= COLS ? pl - 1 : pl, n);
            if (tt.fx[0] && tt.fx[0].inst) i = Math.max(1, i);
            S.drop = { t: tt.id, i }; say(`${e.altKey ? 'Copy' : 'Move'} ${name} to ${tt.name}, place ${i + 1} of its chain. ⌥ copies`); }
          else if (tt) { S.drop = { t: tt.id, i: tt.fx.length, end: true }; say(`${e.altKey ? 'Copy' : 'Move'} ${name} to the end of ${tt.name}'s chain: its fx button is lit. ⌥ copies`); } } }
    }
  });
  function endDrag(e, cancel) {
    if (!drag) return; const d = drag; drag = null; S.held = null; S.heldPan = null;
    if (d.kind === 'grip' && cancel) { if (d.own0) d.t.own = d.own0; else delete d.t.own; }
    if (d.kind === 'slot') { if (d.g) d.g.remove(); const f = d.t.fx[d.i];
      if (!d.moved) say(f.inst ? `Opens ${f.n}` : `Opens the window of ${f.n} on ${d.t.name}, as a name in the list does`);
      else { if (S.drop && !cancel) { const tt = by(S.drop.t); let i = S.drop.i; const copy = e && e.altKey;
          if (copy) tt.fx.splice(i, 0, { ...f }); else { d.t.fx.splice(d.i, 1); if (tt === d.t && d.i < i) i--; tt.fx.splice(i, 0, f); }
          say(`${f.n} ${copy ? 'copied' : 'moved'} from ${d.t.name} to ${tt.name}: one undo step`); } else say('Nothing moved');
        S.drop = null; } }
    render();
  }
  window.addEventListener('pointerup', e => endDrag(e, false));
  root.addEventListener('keydown', e => { if (e.key === 'Escape') { if (drag) endDrag(e, true); S.mon = false; S.pop = null; render(); } });

  // ---------- the page's controls ----------
  document.querySelectorAll('[data-sxh]').forEach(b => b.addEventListener('click', () => setH(+b.dataset.sxh)));
  const sl = document.getElementById('sxHeight'); if (sl) sl.addEventListener('input', () => { S.pop = null; delete tweens.H; S.H = +sl.value; render(); });
  document.querySelectorAll('[data-sxa]').forEach(b => b.addEventListener('click', () => { const a = b.dataset.sxa;
    if (a === 'fx') { S.pop = null; openPop('fx', 'vox'); say("The Vocal's chain, as a list: the fx button of the first line opens it at every height"); }
    if (a === 'io') { S.pop = null; openPop('io', 'vox'); say("The Vocal's routing: the io button of the first line opens it at every height"); }
    if (a === 'tall') { S.pop = null; delete tweens.vx; if (S.vx > S.H) glide('vx', S.H, 190, () => { S.vx = 0; }); else { S.vx = S.H; glide('vx', Math.max(90, S.H + 22), 190); } }
    if (a === 'takes') { const g = by('gr'); g.lanes = !g.lanes; say(g.lanes ? "Guitar Right's take lanes, under its row. T shows and hides every track's, as built" : ''); }
    if (a === 'auto') { S.auto = !S.auto; TR.forEach(t => { if (t.rows) t.shown = S.auto; }); say(S.auto ? "The automation rows, under their tracks: the Vocal reads its Gain row, and its fader's handle follows. A shows and hides them all, as built" : ''); }
    if (a === 'arm') { const v = by('vox'); v.arm = !v.arm; say(v.arm ? 'The Vocal is armed: its input is lit on the bottom line, and io on a low row' : ''); }
    render(); }));

  root.querySelector('.sxrows').addEventListener('scroll', () => { if (S.pop && S.pop.t !== 'master') { S.pop = null; render(); } });
  render(); requestAnimationFrame(frame);
})();
