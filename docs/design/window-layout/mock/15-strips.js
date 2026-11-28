// The mock of the window, 15 of 15: #strips, the header as the strip lying down. A mock of its own,
// inside its section: the edge between headers and lanes, the row's height, faders, slots, the peek.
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
    { id: 'gl', name: 'Guitar Left', c: 2, d: 1, par: 'gtr', vol: -6, pan: -100, fx: [fx('Helix Native'), fx('Tuner')], sends: [{ to: 'Room', lvl: -14 }], out: 'Guitars', base: -9 },
    { id: 'gr', name: 'Guitar Right', c: 3, d: 1, par: 'gtr', vol: -6.5, pan: 100, fx: [fx('Helix Native'), fx('Gate')], sends: [{ to: 'Room', lvl: -14 }], out: 'Guitars', base: -9, takes: 3 },
    { id: 'vox', name: 'Vocal', c: 0, d: 0, vol: -2.5, pan: 0, fx: [fx('EQ'), fx('Compressor'), fx('Saturator'), fx('Delay', { on: false })], sends: [{ to: 'Room', lvl: -9 }], out: 'Master', base: -11, auto: 'read', input: 'in 2' },
    { id: 'room', name: 'Room', c: 5, d: 0, vol: -12, pan: 0, st: true, fx: [fx('Reverb'), fx('EQ')], sends: [], out: 'Master', base: -8 },
  ];
  const MASTER = { id: 'master', name: 'Master', c: -1, d: 0, vol: 0, pan: 0, st: true, master: true, fx: [fx('EQ'), fx('Compressor')], sends: [], out: 'out 1–2' };
  const ALL = [...TR, MASTER], by = id => ALL.find(t => t.id === id);
  // items, in bars, of 16
  const IT = { kick: [[0, 16]], snare: [[0, 16]], oh: [[0, 16]], bass: [[2, 8], [8, 16]], gl: [[2, 10], [10, 16]], gr: [[2, 16]], vox: [[4, 8], [9.5, 15]], room: [] };
  const LV = {}; ALL.forEach(t => LV[t.id] = { l: -150, r: -150, pk: -150, pkT: 0, e: Math.random() });

  // ---------- the sizes: where each block of the strip is ----------
  const LINE = 22, ARR = 264, X_MSR = 121, X_F = 190, F_MIN = 68, F_MAX = 164, SPAN = 164, SLOT = 80, MORE = 26, CAP = 3, PXB = 40, MASTER_H = 46;
  const S = { W: ARR, H: 46, tall: null, play: true, pos: 0, sel: 'vox', peek: null, peekP: 0, held: null, msg: '', mon: false, monitor: { lvl: -6, dim: false, mono: false, swap: false, mute: false }, mix: null, auto: null };
  const faderW = W => clamp(F_MIN + (W - ARR), F_MIN, F_MAX);
  function cols(W) { // the blocks the lanes cover at the arranging width, in the order they are uncovered
    const out = []; let x = X_F + faderW(W) + 12;
    const add = (k, w, label) => { out.push({ k, x, w, label }); x += w + 10; };
    add('pan', 40, 'pan'); add('chain', CAP * SLOT + MORE, 'instrument and fx'); add('sends', 56, 'sends'); add('out', 68, 'out');
    out.end = x - 4; return out;
  }
  const frac = (c, W) => clamp((W - 6 - c.x) / c.w, 0, 1);
  // where the edge rests: the arranging width, the long faders, then after each block
  function rests() { const C = cols(1e4), o = F_MAX - F_MIN; return [['Arrange', ARR], ['Long faders', ARR + o], ...C.map(c => [c.k, c.x + c.w + 6])]; }
  const REST = Object.fromEntries(rests()); S.mix = REST.sends;
  const rowH = t => t.master ? MASTER_H : (S.tall === t.id ? 112 : S.H);
  const shown = () => TR.filter(t => !t.par || by(t.par).open);

  // ---------- pieces ----------
  const dot = on => `<i class="sxdot ${on ? '' : 'off'}" data-k="bypass"></i>`;
  const slot = (t, f, i, cls = '') => `<span class="sxslot ${f.on ? '' : 'off'} ${f.inst ? 'inst' : ''} ${cls}" data-k="slot" data-t="${t.id}" data-i="${i}">${f.inst ? ic('instrument', 's12') : dot(f.on)}<b>${esc(f.n)}</b>${f.n === 'Compressor' || f.n === 'Gate' ? `<u data-gr="${t.id}:${i}"></u>` : ''}${f.n === 'EQ' ? '<svg class="sxeq" viewBox="0 0 40 12" preserveAspectRatio="none"><path d="M0 11 C4 11 5 6 8 6 S14 3.5 18 6 24 9.5 28 6.5 34 3.5 40 3.5"/></svg>' : ''}</span>`;
  const sendBar = (t, s, i) => `<span class="sxsend" data-k="send" data-t="${t.id}" data-i="${i}"><i style="width:${(dbToPos(s.lvl) * 100).toFixed(1)}%"></i><b>→ ${esc(s.to)}</b></span>`;
  const outChip = t => `<span class="chip q sxout" data-k="out" data-t="${t.id}">→ <span>${esc(t.out)}</span></span>`;
  const knob = t => t.master ? '' : `<span class="knob ${Math.abs(t.pan) < 1 ? 'q' : ''}" data-k="pan" data-t="${t.id}"><svg viewBox="1.5 1.5 17 17">${knobInner(t.pan)}</svg><b>${panText(t.pan)}</b></span>`;
  function faderHTML(t, w) {
    const p = dbToPos(t.vol), held = S.held === t.id;
    return `<span class="sxf ${w >= 120 ? 'long' : ''} ${held ? 'held' : ''} ${t.mute ? 'muted' : ''}" data-k="fader" data-t="${t.id}" style="width:${w}px">
      <span class="sxbars ${t.st ? 'st' : ''}" style="--fw:${w}px;--hotx:${(dbToPos(-6) * w).toFixed(1)}px"><i data-ml="${t.id}"></i>${t.st ? `<i data-mr="${t.id}"></i>` : ''}<s data-pk="${t.id}"></s></span>
      <em style="left:${(dbToPos(0) * w).toFixed(1)}px"></em><span class="sxhandle" style="left:${(p * w - 1).toFixed(1)}px"></span><b>${dbText(t.vol)}</b></span>`;
  }

  // ---------- one row: the header's blocks, line by line ----------
  function headerHTML(t, h) {
    const W = S.W, fw = faderW(W), C = cols(W), col = k => C.find(c => c.k === k), out = [];
    const lineY = k => 2 + k * LINE;
    const lineOp = k => k === 0 ? 1 : clamp((h - lineY(k) - 12) / 10, 0, 1); // a line fades in over the last 10 points of its height
    let n = 1; while (lineOp(n) > 0) n++;
    const P = (x, k, html, op = 1, w = null) => { const o = op * lineOp(k); if (o > .01 && html) out.push(`<span class="sxp" style="left:${x.toFixed(1)}px;top:${lineY(k) + 2}px;${w ? `width:${w}px;` : ''}${o < 1 ? `opacity:${o.toFixed(2)}` : ''}">${html}</span>`); };
    const colr = t.master ? 'var(--dim)' : `var(--t${t.c})`;
    out.push(`<i class="sxbar" style="left:${t.d * 10}px;background:${colr}"></i>`);
    const nx = 10 + t.d * 10 + (t.folder ? 14 : 2);
    if (t.folder) P(8 + t.d * 10, 0, `<span class="sxfold" data-k="fold" data-t="${t.id}">${ic(t.open ? 'fdown' : 'right', 's12')}</span>`);
    P(nx, 0, `<span class="sxname" data-k="name" data-t="${t.id}">${esc(t.name)}</span>`, 1, X_MSR - 4 - nx);
    P(X_MSR, 0, `<span class="tb m ${t.mute ? 'on' : ''}" data-k="mute" data-t="${t.id}">M</span>`);
    if (!t.master) { P(X_MSR + 22, 0, `<span class="tb s ${t.solo ? 'on' : ''}" data-k="solo" data-t="${t.id}">S</span>`); if (!t.folder) P(X_MSR + 44, 0, `<span class="tb r ${t.arm ? 'on' : ''}" data-k="arm" data-t="${t.id}">R</span>`); }
    P(X_F, 0, faderHTML(t, fw));
    const fr = k => frac(col(k), W);
    // uncovered: each block in its column on the first line; a taller row gives the chain more lines of the same column
    if (fr('pan') > 0) P(col('pan').x, 0, knob(t), fr('pan'));
    if (fr('chain') > 0) { const c = col('chain'), cap = CAP * n, vis = t.fx.slice(0, cap);
      vis.forEach((f, i) => P(c.x + (i % CAP) * SLOT, Math.floor(i / CAP), slot(t, f, i), fr('chain'), SLOT - 2));
      if (t.fx.length > cap) P(c.x + CAP * SLOT, n - 1, `<span class="chip sxmore" data-k="more" data-t="${t.id}">+${t.fx.length - cap}</span>`, fr('chain'));
      else { const m = vis.length, full = m > 0 && m % CAP === 0; P(c.x + (full ? CAP : m % CAP) * SLOT, full ? m / CAP - 1 : Math.floor(m / CAP), `<span class="chip quiet sxadd" data-k="add" data-t="${t.id}">+</span>`, fr('chain')); }
      if (S.drop && S.drop.t === t.id) P(c.x + Math.min(S.drop.i, CAP) * SLOT - 3, 0, '<i class="sxmark"></i>'); }
    if (fr('sends') > 0 && !t.master) P(col('sends').x, 0, t.sends.length ? sendBar(t, t.sends[0], 0) : `<span class="chip quiet sxadd" data-k="addsend" data-t="${t.id}">+</span>`, fr('sends'), t.sends.length ? 56 : null);
    if (fr('out') > 0) P(col('out').x, 0, outChip(t), fr('out'));
    // covered: the blocks the lanes cover come back on the lines under the name, in the same order
    if (n > 1) {
      let x = 24, k = 1; const end1 = W - 8 - (t.auto ? 34 : 0) - (t.takes ? 30 : 0);
      if (fr('pan') < 1 && !t.master) { P(x, k, knob(t), 1 - fr('pan')); x += 44; }
      if (t.arm && t.input) { P(x, k, `<span class="chip sxin" data-k="input" data-t="${t.id}">${esc(t.input)}</span>`); x += 34; }
      if (fr('chain') < 1) { const o = 1 - fr('chain'), last = n >= 4 ? n - 2 : 1; let i = 0;
        for (; i < t.fx.length; i++) { const lim = (k === 1 ? end1 : W - 8) - (k === last ? MORE + (n === 2 && t.sends.length ? 28 : 0) : 0);
          if (x + SLOT - 2 > lim) { if (k < last) { k++; x = 24; i--; continue; } break; }
          P(x, k, slot(t, t.fx[i], i), o, SLOT - 2); x += SLOT; }
        if (i < t.fx.length) { P(x, k, `<span class="chip sxmore" data-k="more" data-t="${t.id}">+${t.fx.length - i}</span>`, o); x += MORE + 2; }
        else if (!t.fx.length) { P(x, k, `<span class="chip quiet sxadd" data-k="add" data-t="${t.id}">fx +</span>`, o); x += 36; } }
      if (fr('sends') < 1 && !t.master) { const o = 1 - fr('sends');
        if (n >= 3) { const k3 = Math.max(k + 1, 2); let xs = 24; if (lineOp(k3) < 1 && t.sends.length) P(x, k, `<span class="chip q" data-k="more" data-t="${t.id}">${ic('path', 's12')}<span>${t.sends.length}</span></span>`, o * (1 - lineOp(k3)));
          t.sends.forEach((s, i) => { P(xs, k3, sendBar(t, s, i), o, 56); xs += 60; });
          if (!t.sends.length) { P(xs, k3, `<span class="chip quiet sxadd" data-k="addsend" data-t="${t.id}">send +</span>`, o); xs += 48; }
          if (fr('out') < 1) P(xs, k3, outChip(t), 1 - fr('out')); }
        else if (t.sends.length) P(x, k, `<span class="chip q" data-k="more" data-t="${t.id}">${ic('path', 's12')}<span>${t.sends.length}</span></span>`, o); }
      // what belongs to the lanes stays at the edge: the automation mode and the takes
      let xe = W - 8;
      if (t.takes) { xe -= 28; P(xe, 1, `<span class="tb lanes" data-k="takes">${ic('right', 's12')}<span class="cnt">${t.takes}</span></span>`); }
      if (t.auto) { xe -= 34; P(xe, 1, `<span class="chip" data-k="auto">${t.auto}</span>`); }
    }
    return out.join('');
  }
  function itemsHTML(t, h) {
    return (IT[t.id] || []).map(([a, b], i) => { const r = rng(t.id.charCodeAt(0) * 7 + i * 13 + t.id.length), w = (b - a) * PXB, N = Math.round(w / 3); let d = '';
      for (let k = 0; k < N; k++) { const env = t.hit ? Math.max(.08, 1 - ((k / N * (b - a) * t.hit) % 1) * 3) : .45 + .4 * Math.sin(k * .21 + i) * Math.sin(k * .043); const v = Math.max(.04, env * (.55 + .45 * r())) * 46; d += `M${(k / N * 100).toFixed(2)} ${(50 - v).toFixed(1)}V${(50 + v).toFixed(1)}`; }
      return `<span class="sxitem" style="left:${a * PXB}px;width:${w - 1}px;--c:var(--t${t.c})">${h >= 34 ? `<b>${esc(t.name)}</b>` : ''}<svg viewBox="0 0 100 100" preserveAspectRatio="none"><path d="${d}"/></svg></span>`; }).join('');
  }
  const ITEMS = {}; // an item's waveform is drawn once
  function rowHTML(t, y, h) {
    const key = t.id + (h >= 34), covered = cols(S.W).some(c => frac(c, S.W) < 1);
    ITEMS[key] = ITEMS[key] || itemsHTML(t, h);
    return `<div class="sxrow ${S.sel === t.id ? 'sel' : ''} ${t.master ? 'master' : ''}" data-row="${t.id}" style="top:${y}px;height:${h}px">
      <div class="sxl" style="left:${S.W}px">${ITEMS[key]}</div>
      <div class="sxh" style="width:${S.W}px">${headerHTML(t, h)}</div>
      ${covered ? `<span class="sxtab ${S.peek === t.id ? 'on' : ''}" data-k="tab" data-t="${t.id}" style="left:${S.W}px">${ic('right', 's12')}</span>` : ''}
      ${S.peek === t.id && covered ? peekHTML(t, h) : ''}</div>`;
  }
  // the rest of one row's strip, drawn over the lanes: every block the lanes cover, whole
  function peekHTML(t, h) {
    const C = cols(S.W).filter(c => frac(c, S.W) < 1); let x = 18, html = '';
    for (const c of C) {
      if (c.k === 'pan' && !t.master) { html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px">${knob(t)}</span>`; x += 46; }
      if (c.k === 'chain') { t.fx.forEach((f, i) => { html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px;width:${SLOT + 22}px">${slot(t, f, i, 'wide')}</span>`; x += SLOT + 26; }); html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px"><span class="chip quiet sxadd" data-k="add" data-t="${t.id}">+</span></span>`; x += 30; }
      if (c.k === 'sends' && !t.master) { t.sends.forEach((s, i) => { html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px;width:72px">${sendBar(t, s, i)}</span>`; x += 76; }); html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px"><span class="chip quiet sxadd" data-k="addsend" data-t="${t.id}">send +</span></span>`; x += 52; }
      if (c.k === 'out') { html += `<span class="sxp" style="left:${x}px;top:${Math.min(4, (h - 18) / 2)}px">${outChip(t)}</span>`; x += 76; }
    }
    const w = x + 6; S.peekW = w;
    return `<div class="sxpeek" style="left:${S.W}px;width:${(w * S.peekP).toFixed(1)}px;height:${Math.max(26, Math.min(h, 30))}px"><div style="width:${w}px">${html}</div></div>`;
  }

  // ---------- the whole mock ----------
  function render() {
    const W = S.W, fw = faderW(W), C = cols(W);
    const tick = (db, lbl) => `<i style="left:${(X_F + dbToPos(db) * fw).toFixed(1)}px" class="${db === 0 ? 'z' : ''}"></i>${lbl && (fw >= 120 || db === 0 || db === -24) ? `<b style="left:${(X_F + dbToPos(db) * fw).toFixed(1)}px">${lbl}</b>` : ''}`;
    const heads = C.map(c => frac(c, W) > .5 ? `<span style="left:${c.x}px;opacity:${frac(c, W).toFixed(2)}">${c.label}</span>` : '').join('');
    const bars = Array.from({ length: 17 }, (_, i) => `<b style="left:${i * PXB + 4}px">${i + 1}</b>`).join('');
    root.querySelector('.sxhead').innerHTML = `<div class="sxcorner" style="width:${W}px">${tick(-48)}${tick(-24, '24')}${tick(-12, '12')}${tick(-6, '6')}${tick(0, '0')}${tick(6, '6')}${heads}</div><div class="sxruler" style="left:${W}px">${bars}</div>`;
    let y = 0; const rows = shown().map(t => { const h = rowH(t), s = rowHTML(t, y, h); y += h; return s; }).join('');
    const x0 = X_F + dbToPos(0) * fw, held = S.held && by(S.held);
    root.querySelector('.sxin').style.height = y + 'px';
    root.querySelector('.sxin').innerHTML = rows + `<i class="sxzero ${held ? 'on' : ''}" style="left:${x0.toFixed(1)}px"></i>${held ? `<i class="sxheld" style="left:${(X_F + dbToPos(held.vol) * fw).toFixed(1)}px"></i>` : ''}<i class="sxplay" style="left:${Math.round(W + S.pos * PXB)}px"></i>`;
    root.querySelector('.sxmaster').style.height = MASTER_H + 'px';
    root.querySelector('.sxmaster').innerHTML = rowHTML(MASTER, 0, MASTER_H) + `<i class="sxzero ${held ? 'on' : ''}" style="left:${x0.toFixed(1)}px"></i>${held ? `<i class="sxheld" style="left:${(X_F + dbToPos(held.vol) * fw).toFixed(1)}px"></i>` : ''}`;
    root.querySelector('.sxedge').style.left = (W - 4) + 'px';
    const top = root.querySelector('.sxtop'), wide = W >= REST['Long faders'] + 20, m = S.monitor;
    top.innerHTML = `<span class="sxb ${wide ? 'on' : ''}" data-k="mixw" title="Mix width">${ic('mixer')}<span>Mix width</span><kbd>⌘1</kbd></span>
      <span class="sxb ${S.play ? 'on' : ''}" data-k="play">${ic(S.play ? 'stop' : 'play')}</span>
      <span class="sxmsg">${esc(S.msg)}</span>
      <span class="sxb sxmonb ${S.mon ? 'on' : ''}" data-k="mon">${ic('speaker')}<span class="mono">${m.mute ? 'muted' : dbText(m.lvl - (m.dim ? 20 : 0))}</span>${m.dim ? '<span class="sxtag">dim</span>' : ''}${m.mono ? '<span class="sxtag">mono</span>' : ''}</span>`;
    const pop = root.querySelector('.sxmon');
    pop.hidden = !S.mon;
    if (S.mon) pop.innerHTML = `<b>Monitor</b><div class="r">${['dim', 'mono', 'swap', 'mute'].map(k => `<span class="tb w ${m[k] ? 'on' : ''}" data-k="monb" data-v="${k}">${k[0].toUpperCase() + k.slice(1)}</span>`).join('')}</div>
      <span class="sxsend big" data-k="monlvl"><i style="width:${(dbToPos(m.lvl) * 100).toFixed(1)}%"></i><b>Level ${dbText(m.lvl)} dB</b></span>
      <div class="r"><span class="sxslot wide">${dot(true)}<b>Room correction</b></span><span class="chip quiet">+</span></div><small>This machine's, not the project's: no undo step, as built.</small>`;
    document.querySelectorAll('[data-sxw]').forEach(b => b.classList.toggle('on', Math.abs(REST[b.dataset.sxw] - S.W) < 1));
    document.querySelectorAll('[data-sxh]').forEach(b => b.classList.toggle('on', !S.tall && +b.dataset.sxh === S.H));
    const tl = document.querySelector('[data-sxa="tall"]'); if (tl) tl.classList.toggle('on', !!S.tall);
    const sl = document.getElementById('sxHeight'); if (sl && +sl.value !== S.H) sl.value = S.H;
    const ho = document.getElementById('sxHeightOut'); if (ho) ho.textContent = S.H + ' pt';
    const wo = document.getElementById('sxWidthOut'); if (wo) wo.textContent = Math.round(S.W) + ' pt';
    meters(0);
  }
  const say = m => { S.msg = m; };

  // ---------- gliding: the edge, the peek ----------
  const tweens = {};
  function glide(key, to, ms = 190, done) { const from = S[key], t0 = performance.now(); tweens[key] = { from, to, t0, ms, done }; }
  function stepTweens(now) { let any = false;
    for (const k in tweens) { const w = tweens[k], u = clamp((now - w.t0) / w.ms, 0, 1), e = 1 - (1 - u) ** 3; S[k] = w.from + (w.to - w.from) * e; any = true; if (u >= 1) { S[k] = w.to; delete tweens[k]; if (w.done) w.done(); } }
    return any; }
  const nearestRest = W => rests().map(r => r[1]).reduce((a, b) => Math.abs(b - W) < Math.abs(a - W) ? b : a);

  // ---------- levels ----------
  const sum = (...d) => { const p = d.reduce((a, x) => a + 10 ** (x / 10), 0); return p > 0 ? 10 * Math.log10(p) : -150; };
  function meters(dt) {
    const anySolo = TR.some(t => t.solo), soloed = t => t.solo || (t.par && by(t.par).solo) || (t.folder && TR.some(c => c.par === t.id && c.solo));
    const raw = {};
    for (const t of TR) if (!t.folder) { const L = LV[t.id], has = S.play && (t.id === 'room' || (IT[t.id] || []).some(([a, b]) => S.pos >= a && S.pos < b));
      if (dt) { const ph = t.hit ? Math.max(0, 1 - ((S.pos * t.hit) % 1) * 2.4) : null; L.e += (Math.random() - .5) * dt * 9; L.e = clamp(L.e, 0, 1); L.x = has ? t.base + (ph != null ? -26 * (1 - ph) : -7 * L.e) : -150; }
      const silent = t.mute || (anySolo && !soloed(t)) || (t.par && by(t.par).mute);
      raw[t.id] = silent || L.x == null ? -150 : L.x + t.vol; }
    raw.room = TR.find(t => t.id === 'room').mute || (anySolo && !soloed(by('room'))) ? -150 : sum(...TR.filter(t => t.sends.length && raw[t.id] > -150).map(t => raw[t.id] + t.sends[0].lvl)) + by('room').vol + 8;
    for (const t of TR) if (t.folder) raw[t.id] = t.mute ? -150 : sum(...TR.filter(c => c.par === t.id).map(c => raw[c.id])) + t.vol;
    raw.master = MASTER.mute ? -150 : sum(...TR.filter(t => !t.par).map(t => raw[t.id])) + MASTER.vol - 3;
    const now = performance.now(), fw = faderW(S.W);
    for (const t of ALL) { const L = LV[t.id], target = raw[t.id], pl = t.st ? clamp(t.pan, -100, 100) / 100 : 0, wob = t.st ? Math.sin(now / 300 + t.id.length) * 1.2 : 0;
      const tl = target + wob + (pl > 0 ? -12 * pl : 0), tr = target - wob + (pl < 0 ? 12 * pl : 0);
      if (dt) { L.l = tl > L.l ? tl : Math.max(tl, L.l - dt * 38); L.r = tr > L.r ? tr : Math.max(tr, L.r - dt * 38); const top = Math.max(L.l, L.r); if (top >= L.pk || now - L.pkT > 1400) { L.pk = top; L.pkT = now; } } }
    root.querySelectorAll('[data-ml]').forEach(el => { el.style.width = (dbToPos(LV[el.dataset.ml].l) * fw).toFixed(1) + 'px'; });
    root.querySelectorAll('[data-mr]').forEach(el => { el.style.width = (dbToPos(LV[el.dataset.mr].r) * fw).toFixed(1) + 'px'; });
    root.querySelectorAll('[data-pk]').forEach(el => { const p = LV[el.dataset.pk].pk; el.style.left = (dbToPos(p) * fw).toFixed(1) + 'px'; el.style.opacity = p > -60 ? 1 : 0; });
    root.querySelectorAll('[data-gr]').forEach(el => { const [id] = el.dataset.gr.split(':'), l = Math.max(LV[id].l, LV[id].r); el.style.width = clamp((l + 22) * 4, 0, 100) + '%'; });
  }
  let seen = true, last = 0;
  new IntersectionObserver(es => { seen = es[es.length - 1].isIntersecting; }).observe(root);
  function frame(now) {
    const dt = Math.min(.05, (now - last) / 1000 || 0); last = now;
    if (seen) { if (S.play) S.pos = (S.pos + dt * .5) % 16;
      if (stepTweens(now) || drag) render(); else { const ph = root.querySelector('.sxplay'); if (ph) ph.style.left = Math.round(S.W + S.pos * PXB) + 'px'; meters(dt); } }
    requestAnimationFrame(frame);
  }

  // ---------- the pointer ----------
  let drag = null;
  const closePeek = () => { if (S.peek) glide('peekP', 0, 130, () => { S.peek = null; }); };
  function openPeek(id) { if (S.peek === id) return closePeek(); S.peek = id; S.peekP = 0; glide('peekP', 1, 170); say(`The rest of ${by(id).name}'s strip, over the lanes: Esc or a press elsewhere puts it back`); }
  function setW(to, ms) { delete tweens.W; glide('W', to, ms); closePeek(); }
  root.addEventListener('pointerdown', e => {
    if (e.button) return; root.focus({ preventScroll: true });
    const el = e.target.closest('[data-k]'), k = el && el.dataset.k, t = el && el.dataset.t && by(el.dataset.t), x = e.clientX, y = e.clientY;
    if (S.mon && !e.target.closest('.sxmon') && k !== 'mon') S.mon = false;
    if (S.peek && !e.target.closest('.sxpeek') && k !== 'tab' && k !== 'more') closePeek();
    if (e.target.closest('.sxedge')) { if (e.detail >= 2) { setW(S.W > ARR + 20 ? ARR : S.mix); return render(); } drag = { kind: 'edge', x, w0: S.W }; delete tweens.W; return e.preventDefault(); }
    if (!k) { const r = e.target.closest('[data-row]'); if (r && e.target.closest('.sxh')) { S.sel = r.dataset.row; } return render(); }
    e.preventDefault();
    const tog = (key, what) => { t[key] = !t[key]; say(`${what} ${t.name}: ${t[key] ? 'on' : 'off'}`); };
    if (k === 'mute') tog('mute', 'Mute'); else if (k === 'solo') tog('solo', 'Solo'); else if (k === 'arm') { tog('arm', 'Arm'); if (t.arm && t.input) say(`${t.name} is armed: its input comes in at the start of its second line`); }
    else if (k === 'fold') { t.open = !t.open; }
    else if (k === 'name') { S.sel = t.id; }
    else if (k === 'fader') { S.sel = t.id; if (e.detail >= 2) { t.vol = 0; say(`${t.name} at 0.0 dB`); } else { drag = { kind: 'fader', t, x, p0: dbToPos(t.vol) }; S.held = t.id; } }
    else if (k === 'pan') { if (e.detail >= 2) t.pan = 0; else drag = { kind: 'pan', t, x, y, p0: t.pan }; }
    else if (k === 'send') { drag = { kind: 'send', s: t.sends[+el.dataset.i], t, x, p0: dbToPos(t.sends[+el.dataset.i].lvl) }; }
    else if (k === 'bypass') { const s = e.target.closest('[data-k="slot"]'); if (s && s.dataset.t) { const tt = by(s.dataset.t), f = tt.fx[+s.dataset.i]; f.on = !f.on; say(`${f.n} on ${tt.name}: ${f.on ? 'working' : 'bypassed'}`); } }
    else if (k === 'slot' && t) { drag = { kind: 'slot', t, i: +el.dataset.i, x, y, moved: false }; }
    else if (k === 'tab' || k === 'more') openPeek(t.id);
    else if (k === 'add') say(`Add fx to ${t.name}: asks in the palette, as everywhere`);
    else if (k === 'addsend') say(`Add a send from ${t.name}: asks in the palette where to`);
    else if (k === 'out') say(`Where ${t.name} goes: asks in the palette`);
    else if (k === 'input') say(`The input of ${t.name}: the menu of inputs`);
    else if (k === 'auto') say('The automation mode: its menu, as built');
    else if (k === 'takes') say('Shows the take lanes, as built');
    else if (k === 'mixw') { if (S.W > ARR + 20) { S.mix = nearestRest(S.W); setW(ARR); } else setW(S.mix); }
    else if (k === 'play') { S.play = !S.play; }
    else if (k === 'mon') { S.mon = !S.mon; }
    else if (k === 'monb') { S.monitor[el.dataset.v] = !S.monitor[el.dataset.v]; }
    else if (k === 'monlvl') { drag = { kind: 'monlvl', x, p0: dbToPos(S.monitor.lvl) }; }
    render();
  });
  window.addEventListener('pointermove', e => {
    if (!drag) return; const dx = e.clientX - drag.x, fine = e.shiftKey ? .2 : 1;
    if (drag.kind === 'edge') { S.W = clamp(drag.w0 + dx, ARR, cols(1e4).end + 4); }
    else if (drag.kind === 'fader') { drag.t.vol = Math.round(posToDb(clamp(drag.p0 + dx * fine / SPAN, 0, 1)) * 10) / 10; if (drag.t.vol < -100) drag.t.vol = -150; say(`${drag.t.name} ${dbText(drag.t.vol)} dB: the line down the column is where it stands`); }
    else if (drag.kind === 'pan') { drag.t.pan = Math.round(clamp(drag.p0 + (dx - (e.clientY - drag.y)) * fine / 52 * 200, -100, 100)); }
    else if (drag.kind === 'send') { drag.s.lvl = Math.round(posToDb(clamp(drag.p0 + dx * fine / 100, 0, 1))); if (drag.s.lvl < -100) drag.s.lvl = -150; say(`${drag.t.name} to ${drag.s.to}: ${dbText(drag.s.lvl)} dB`); }
    else if (drag.kind === 'monlvl') { S.monitor.lvl = Math.round(posToDb(clamp(drag.p0 + dx * fine / 160, 0, 1)) * 2) / 2; }
    else if (drag.kind === 'slot') {
      if (!drag.moved && Math.hypot(dx, e.clientY - drag.y) > 4 && !drag.t.fx[drag.i].inst) { drag.moved = true; closePeek();
        const c = cols(1e4).find(c => c.k === 'chain'); if (frac(c, S.W) < 1) { S.auto = S.W; glide('W', REST.chain, 200); } // the headers open by themselves so the other chains are there to aim at
        const g = document.createElement('span'); g.className = 'sxghost'; g.innerHTML = `<i class="sxdot"></i><b>${esc(drag.t.fx[drag.i].n)}</b><small></small>`; document.body.appendChild(g); drag.g = g; }
      if (drag.moved) { drag.g.style.left = (e.clientX + 8) + 'px'; drag.g.style.top = (e.clientY + 10) + 'px'; drag.g.querySelector('small').textContent = e.altKey ? ' copy' : '';
        const r = document.elementFromPoint(e.clientX, e.clientY), rowEl = r && r.closest('[data-row]'); S.drop = null;
        if (rowEl) { const tt = by(rowEl.dataset.row), c = cols(S.W).find(c => c.k === 'chain'), px = e.clientX - root.getBoundingClientRect().left;
          let i = clamp(Math.round((px - c.x) / SLOT), 0, tt.fx.length); if (tt.fx[0] && tt.fx[0].inst) i = Math.max(1, i); if (px < c.x - 20 || px > c.x + c.w + 30) i = tt.fx.length;
          S.drop = { t: tt.id, i }; say(`${e.altKey ? 'Copy' : 'Move'} ${drag.t.fx[drag.i].n} to ${tt.name}, place ${i + 1} of its chain. ⌥ copies`); } }
    }
  });
  function endDrag(e, cancel) {
    if (!drag) return; const d = drag; drag = null; S.held = null;
    if (d.kind === 'edge') { const to = nearestRest(S.W); if (to > ARR + 20) S.mix = to; glide('W', to, 150); say(to === ARR ? 'The arranging width' : `The edge rests after ${rests().find(r => r[1] === to)[0].toLowerCase()}`); }
    if (d.kind === 'slot') { if (d.g) d.g.remove(); const f = d.t.fx[d.i];
      if (!d.moved) say(f.inst ? `Opens ${f.n}` : `Opens the window of ${f.n} on ${d.t.name}, as a name in the header's list does now`);
      else { if (S.drop && !cancel) { const tt = by(S.drop.t); let i = S.drop.i; const copy = e && e.altKey;
          if (copy) tt.fx.splice(i, 0, { ...f }); else { d.t.fx.splice(d.i, 1); if (tt === d.t && d.i < i) i--; tt.fx.splice(i, 0, f); }
          say(`${f.n} ${copy ? 'copied' : 'moved'} from ${d.t.name} to ${tt.name}: one undo step`); } else say('Nothing moved');
        S.drop = null; if (S.auto != null) { const back = S.auto; S.auto = null; setTimeout(() => glide('W', back, 220), 420); } } }
    render();
  }
  window.addEventListener('pointerup', e => endDrag(e, false));
  root.addEventListener('keydown', e => { if (e.key === 'Escape') { if (drag) endDrag(e, true); S.mon = false; closePeek(); render(); } });

  // ---------- the page's controls ----------
  document.querySelectorAll('[data-sxw]').forEach(b => b.addEventListener('click', () => { const to = REST[b.dataset.sxw]; if (to > ARR + 20) S.mix = to; setW(to, 240); }));
  document.querySelectorAll('[data-sxh]').forEach(b => b.addEventListener('click', () => { S.tall = null; delete tweens.H; glide('H', +b.dataset.sxh, 260); tweens.H.done = () => { S.H = Math.round(S.H); }; }));
  const sl = document.getElementById('sxHeight'); if (sl) sl.addEventListener('input', () => { delete tweens.H; S.tall = null; S.H = +sl.value; render(); });
  document.querySelectorAll('[data-sxa]').forEach(b => b.addEventListener('click', () => { const a = b.dataset.sxa;
    if (a === 'tall') { S.tall = S.tall ? null : 'vox'; S.sel = 'vox'; say(S.tall ? 'Only the Vocal is tall: its whole chain, its send and where it goes, under its name' : ''); }
    if (a === 'peek') { if (S.W > REST.pan) setW(ARR); S.peek = null; openPeek('vox'); }
    if (a === 'arm') { const v = by('vox'); v.arm = !v.arm; say(v.arm ? 'The Vocal is armed: its input comes in at the start of its second line' : ''); }
    render(); }));

  render(); requestAnimationFrame(frame);
})();
