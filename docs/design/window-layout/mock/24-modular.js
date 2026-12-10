// The mock of the window, 24: a modular synth and modulation (proposal, #modular). The Pedal board's graph made an
// instrument: synth nodes (oscillators, filter, envelopes, LFO, sequencer…) and control cables, thin and diamond-ended,
// that land on a node's row and move it; MIDI and audio in and out, and nodes that turn MIDI into controls and back. A
// Modular's MIDI out plays another track; its Mod outs, an LFO of a row's own,
// or another track's level move any automation row, plug-in values too, drawn as a band around the row's curve.
'use strict';

{
  const st = document.createElement('style');
  st.textContent = `
.mcanvas { position: relative; background: var(--groove); border-bottom: 1px solid var(--line); overflow: hidden;
  background-image: radial-gradient(circle, color-mix(in srgb, var(--faint) 35%, transparent) 1px, transparent 1.2px); background-size: 16px 16px; }
.mcanvas .bnode { height: auto; }
.mcanvas .bnode.ctl { background: color-mix(in srgb, var(--ctl) 16%, var(--panel)); border-color: color-mix(in srgb, var(--ctl) 45%, var(--line)); }
.mcanvas .bnode svg.mg { display: block; margin-top: auto; }
.mcanvas .mlab { position: absolute; font: 7.5px var(--f-mono); color: var(--ctl); white-space: nowrap; transform: translateX(-50%); pointer-events: none; }
.mcanvas .mamt { position: absolute; font: 600 8px var(--f-mono); color: var(--ctl); background: var(--panel); border: 1px solid color-mix(in srgb, var(--ctl) 55%, var(--line));
  border-radius: 6px; padding: 0 3px; line-height: 11px; transform: translate(-50%, -50%); cursor: ns-resize; white-space: nowrap; }
.mport { position: absolute; width: 9px; height: 9px; box-sizing: border-box; transform: rotate(45deg); background: var(--panel); border: 2px solid var(--ctl); cursor: crosshair; z-index: 1; }
.mport.o { background: var(--ctl); } .mport:hover { background: var(--accent); border-color: var(--accent); }
.mseq { display: flex; gap: 1.5px; align-items: flex-end; height: 26px; margin-top: auto; }
.mseq i { flex: 1; background: var(--ctl); opacity: .8; border-radius: 1px; } .mseq i.off { opacity: .18; } .mseq i.now { background: var(--accent); opacity: 1; }
.mpanel { display: grid; grid-template-columns: 300px 1fr 1fr; gap: 0 14px; align-items: start; }
.mpanel .bipic { grid-row: span 6; }
.param .md { display: block; font: 9.5px var(--f-mono); color: var(--ctl); margin-top: 1px; }
.param .md::before { content: '◆ '; font-size: 7px; }
.hdr.sub .modchip { flex: none; height: 16px; padding: 0 5px; border-radius: 8px; font: 9.5px var(--f-mono); color: var(--ctl); background: color-mix(in srgb, var(--ctl) 14%, transparent);
  border: 1px solid color-mix(in srgb, var(--ctl) 50%, var(--line)); cursor: pointer; white-space: nowrap; }
.hdr.sub .modchip.on { background: var(--ctl); color: var(--bg); }
.pop.modpop { width: 300px; padding: 8px 10px 10px; font-size: 11.5px; }
.modpop h4 { margin: 0 0 6px; font-size: 12px; font-weight: 600; } .modpop h4 small { font-weight: 400; color: var(--faint); margin-left: 6px; }
.modpop .seg { display: flex; gap: 2px; margin: 0 0 8px; padding: 2px; border-radius: 6px; background: var(--groove); }
.modpop .seg button { flex: 1; height: 20px; border: 0; border-radius: 4px; background: none; color: var(--dim); font: 10.5px var(--f-ui); cursor: pointer; }
.modpop .seg button.on { background: var(--panel); color: var(--text); box-shadow: 0 0 0 1px var(--line); }
.modpop .shapes { display: flex; gap: 4px; margin-bottom: 6px; }
.modpop .shapes button { width: 34px; height: 22px; border: 1px solid var(--line); border-radius: 4px; background: none; cursor: pointer; display: grid; place-items: center; }
.modpop .shapes button.on { border-color: var(--ctl); background: color-mix(in srgb, var(--ctl) 15%, transparent); }
.modpop .shapes svg { width: 26px; height: 14px; }
.modpop .src { display: flex; align-items: center; gap: 8px; height: 24px; padding: 0 6px; border-radius: 4px; cursor: pointer; }
.modpop .src:hover { background: var(--line); } .modpop .src.on { box-shadow: inset 0 0 0 1px var(--ctl); }
.modpop .src .k { margin-left: auto; color: var(--faint); font: 10px var(--f-mono); }
.modpop .foot { display: flex; gap: 6px; margin-top: 8px; padding-top: 8px; border-top: 1px solid var(--line); }
.plugwin.moddev .pbody { padding: 8px 10px 10px; max-height: none; overflow: visible; display: block; }
.moddev .mvh { display: flex; align-items: baseline; gap: 6px; margin: 10px 0 4px; font-size: 11px; font-weight: 600; } .moddev .mvh small { font-weight: 400; color: var(--faint); }
.moddev .mv { display: grid; grid-template-columns: 1fr 64px 46px 14px; gap: 6px; align-items: center; height: 24px; font-size: 11px; border-bottom: 1px solid var(--line); }
.moddev .mv .a { position: relative; height: 6px; border-radius: 3px; background: var(--groove); }
.moddev .mv .a i { position: absolute; top: 0; height: 6px; border-radius: 3px; background: var(--ctl); }
.moddev .mv .a::after { content: ''; position: absolute; left: 50%; top: -2px; width: 1px; height: 10px; background: var(--faint); }
.moddev .mv .v { font: 10px var(--f-mono); color: var(--ctl); text-align: right; } .moddev .mv b { font-weight: 400; color: var(--faint); cursor: pointer; }
.moddev .mvadd { display: flex; gap: 6px; align-items: center; margin-top: 8px; font-size: 10.5px; color: var(--faint); }
.moddev .mvadd .mport { position: static; transform: rotate(45deg); flex: none; }
.qport { position: absolute; width: 9px; height: 9px; box-sizing: border-box; border-radius: 1.5px; background: var(--panel); border: 2px solid var(--midi); cursor: crosshair; z-index: 1; }
.qport.o { background: var(--midi); } .qport:hover { background: var(--accent); border-color: var(--accent); }
.mcanvas .bnode.io { background: var(--panel); border-color: color-mix(in srgb, var(--io) 60%, var(--line)); } .mcanvas .bnode.io .bsub { color: var(--dim); }
.win { --ctl: #3fb6c9; --midi: #b07ad8; }`;
  document.head.appendChild(st);
}

// ---------- the patches ----------
// a node: id, name, place, what it is (snd: sound in and out; ctl: controls only; jack: Keys, Out), its line under the name,
// its picture, its sound ins and outs, the rows that take a control (top edge; left edge on a node of controls only), its control outs
const MCOL = i => 130 + i * 128, MROW = [14, 94, 174], MID = 134;
const mn = (id, n, x, y, o) => ({ id, n, x, y, w: 104, h: 62, kind: 'snd', ins: 1, outs: 1, cin: [], cout: [], ...(o.kind === 'ctl' ? { ins: 0, outs: 0 } : {}), ...o });
function PATCH_ACID() {
  return { name: 'Acid bass', sel: 'flt', nodes: [
    mn('midiin', 'MIDI in', 8, 14, { kind: 'io', io: 'var(--midi)', w: 96, h: 50, ins: 0, outs: 0, sub: 'the track’s input', mo: [48, 50] }),
    mn('keys', 'MIDI to CV', 8, 100, { kind: 'jack', w: 96, h: 118, ins: 0, outs: 0, sub: 'Mono', cout: ['Pitch', 'Gate', 'Velocity', 'Wheel'], mi: [48, 0] }),
    mn('env1', 'Env 1', MCOL(0), MROW[0], { kind: 'ctl', ins: 0, outs: 0, sub: 'A 2 · D 180 · S 20 %', g: 'adsr', cin: ['gate'], cout: ['Out'] }),
    mn('lfo', 'LFO', MCOL(1), MROW[0], { kind: 'ctl', ins: 0, outs: 0, sub: 'Triangle · 1/8', g: 'tri', cin: ['rate'], cout: ['Out'] }),
    mn('env2', 'Env 2', MCOL(3), MROW[0], { kind: 'ctl', ins: 0, outs: 0, sub: 'A 1 · D 300 · S 70 %', g: 'adsr2', cin: ['gate'], cout: ['Out'] }),
    mn('mod1', 'Mod 1', MCOL(6), MROW[0], { kind: 'ctl', ins: 0, outs: 0, w: 116, sub: '→ Guitar Left · Pan', g: 'out', cin: ['in'], cout: [] }),
    mn('osca', 'Osc A', MCOL(0), MROW[1], { ins: 0, sub: 'Saw · 0 st', g: 'saw', cin: ['pitch'] }),
    mn('oscb', 'Osc B', MCOL(0), MROW[2] + 4, { ins: 0, sub: 'Square · −12 st', g: 'sq', cin: ['pitch'] }),
    mn('mix', 'Mix', MCOL(1), MID, { kind: 'route', w: 80, ins: 2, sub: 'A + B' }),
    mn('flt', 'Filter', MCOL(2), MID, { sub: 'Low pass 24 · 320 Hz', g: 'lp', cin: ['cutoff'] }),
    mn('amp', 'Amp', MCOL(3), MID, { sub: 'Level −6 dB', g: 'vca', cin: ['level'] }),
    mn('voices', 'Voices', MCOL(4), MID, { kind: 'route', w: 84, sub: 'Mono · 1 voice' }),
    mn('sat', 'Saturator', MCOL(5), MID, { sub: 'Tape · 40 %', g: 'sat', builtin: true }),
    mn('echo', 'Tape echo', MCOL(6), MID, { sub: '3/16 · 35 %', g: 'echo', builtin: true }),
    mn('out', 'Audio out', MCOL(7) - 6, MID, { kind: 'jack', w: 84, outs: 0, sub: '−3.2 dB' }),
  ], midi: [['midiin', 'keys']], snd: [['osca', 0, 'mix', 0], ['oscb', 0, 'mix', 1], ['mix', 0, 'flt', 0], ['flt', 0, 'amp', 0], ['amp', 0, 'voices', 0], ['voices', 0, 'sat', 0], ['sat', 0, 'echo', 0], ['echo', 0, 'out', 0]],
  ctl: [{ f: 'keys', o: 0, t: 'osca', r: 'pitch' }, { f: 'keys', o: 0, t: 'oscb', r: 'pitch' }, { f: 'keys', o: 1, t: 'env1', r: 'gate' }, { f: 'keys', o: 1, t: 'env2', r: 'gate' },
    { f: 'keys', o: 2, t: 'amp', r: 'level' }, { f: 'env1', o: 0, t: 'flt', r: 'cutoff', a: '+60 %' }, { f: 'lfo', o: 0, t: 'flt', r: 'cutoff', a: '+20 %' },
    { f: 'env2', o: 0, t: 'amp', r: 'level', a: '100 %' }, { f: 'lfo', o: 0, t: 'mod1', r: 'in' }] };
}
// a track that makes no sound: a sequencer kept in the song's key plays the Bass; two Mod outs move rows elsewhere
function PATCH_SEQ() {
  return { name: 'Seq Lab', sel: 'cv2m', nodes: [
    mn('seq', 'Sequencer', 20, 24, { kind: 'ctl', w: 232, h: 92, sub: '16 steps · 1/16 · follows the song', g: 'seq', cin: ['reset'], cout: ['Note', 'Gate', 'Value'] }),
    mn('q', 'Quantize', MCOL(2), 12, { kind: 'ctl', h: 52, sub: 'E minor · the song’s key', g: 'stairs', cin: ['in'], cout: ['Note'] }),
    mn('cv2m', 'CV to MIDI', MCOL(4) - 40, 24, { kind: 'ctl', w: 116, h: 92, sub: 'notes · channel 1', g: 'stairs', cin: ['note', 'gate', 'velocity'], cout: [], mo: [116, 46] }),
    mn('midiout', 'MIDI out', MCOL(6) - 40, 46, { kind: 'io', io: 'var(--midi)', w: 140, h: 50, ins: 0, outs: 0, sub: '→ Bass (Surge XT)', mi: [0, 25] }),
    mn('ain', 'Audio in', 20, 172, { kind: 'io', io: 'var(--dim)', w: 120, h: 54, ins: 0, outs: 1, sub: 'EZdrummer 3, as a sidechain' }),
    mn('fol', 'Follower', 196, 168, { kind: 'conv', ins: 1, outs: 0, sub: 'audio to CV · 5 / 120 ms', g: 'adsr', cout: ['Level'] }),
    mn('mod1', 'Mod 1', 376, 168, { kind: 'ctl', w: 120, sub: '→ Bass · Volume (duck)', g: 'out', cin: ['in'], cout: [] }),
    mn('sh', 'Random', MCOL(4) + 20, 172, { kind: 'ctl', sub: 'Sample and hold · 1/2', g: 'sh', cin: ['rate'], cout: ['Out'] }),
    mn('mod2', 'Mod 2', MCOL(6), 172, { kind: 'ctl', w: 120, sub: '→ Bass · Saturator drive', g: 'out', cin: ['in'], cout: [] }),
  ], midi: [['cv2m', 'midiout']], snd: [['ain', 0, 'fol', 0]],
  ctl: [{ f: 'seq', o: 0, t: 'q', r: 'in' }, { f: 'q', o: 0, t: 'cv2m', r: 'note' }, { f: 'seq', o: 1, t: 'cv2m', r: 'gate' }, { f: 'seq', o: 2, t: 'cv2m', r: 'velocity', a: '+80 %' },
    { f: 'fol', o: 0, t: 'mod1', r: 'in' }, { f: 'sh', o: 0, t: 'mod2', r: 'in' }] };
}

// ---------- drawing the patch ----------
const MOD_H = 280;
const mOf = (g, id) => g.nodes.find(d => d.id === id);
const leftIns = d => d.kind === 'ctl' || d.kind === 'jack' || d.kind === 'conv';
const mSnd = (d, out, k) => { const n = out ? d.outs : d.ins; return [d.x + (out ? d.w : 0), d.y + (d.kind === 'snd' || d.kind === 'route' ? 31 : d.h / 2) + (n > 1 ? (k - (n - 1) / 2) * 20 : 0)]; };
const mCout = (d, k) => { const n = d.cout.length; return d.kind === 'snd' ? [d.x + d.w, d.y + d.h - 9] : [d.x + d.w, d.y + (d.kind === 'jack' ? 30 : 0) + (d.h - (d.kind === 'jack' ? 30 : 0)) * (k + 1) / (n + 1)]; };
const mCin = (d, r) => { const k = d.cin.indexOf(r), n = d.cin.length;
  return leftIns(d) ? [d.x, d.y + d.h * (k + 1) / (n + 1)] : [d.x + d.w * (k + 1) / (n + 1), d.y]; };
function glyph(k, w = 92, h = 16) {
  const p = f => { let s = ''; for (let i = 0; i <= 60; i++) { const u = i / 60; s += (i ? 'L' : 'M') + (u * w).toFixed(1) + ' ' + (h - 2 - f(u) * (h - 4)).toFixed(1); } return s; };
  const F = { saw: u => (u * 3) % 1, sq: u => (u * 3) % 1 < .4 ? 1 : 0, tri: u => 1 - Math.abs(((u * 2) % 1) * 2 - 1), sine: u => .5 + .5 * Math.sin(u * 2 * Math.PI * 1.5),
    adsr: u => u < .05 ? u / .05 : u < .3 ? 1 - .8 * (u - .05) / .25 : u < .75 ? .2 : .2 * (1 - (u - .75) / .25), adsr2: u => u < .03 ? u / .03 : u < .3 ? 1 - .3 * (u - .03) / .27 : u < .8 ? .7 : .7 * (1 - (u - .8) / .2),
    lp: u => u < .45 ? .6 : u < .55 ? .6 + 3.5 * (u - .45) * (1 - (u - .45) * 10) + .2 : Math.max(0, .75 - (u - .55) * 2.2), vca: u => Math.min(1, u * 1.4), sat: u => .5 + .5 * Math.tanh(4 * (u - .5)) / Math.tanh(2),
    echo: u => [0, .25, .5, .75].reduce((a, t, i) => a + (Math.abs(u - t - .05) < .03 ? .9 * .55 ** i : 0), 0), sh: u => [.3, .8, .5, .1, .9, .6, .2, .7][Math.min(7, Math.floor(u * 8))],
    stairs: u => Math.floor(u * 6) / 6, out: u => .5 };
  if (k === 'out') return `<svg class="mg" width="${w}" height="${h}"><path d="M2 ${h / 2}H${w - 10}M${w - 14} ${h / 2 - 4}L${w - 9} ${h / 2}L${w - 14} ${h / 2 + 4}" fill="none" stroke="var(--ctl)" stroke-width="1.4"/></svg>`;
  const ctl = ['tri', 'sine', 'adsr', 'adsr2', 'sh', 'stairs'].includes(k);
  return `<svg class="mg" width="${w}" height="${h}"><path d="${p(F[k])}" fill="none" stroke="${ctl ? 'var(--ctl)' : 'var(--text)'}" stroke-width="1.3" opacity=".85"/></svg>`;
}
const SEQ = [[.8, 1], [.3, 1], [.5, 0], [.8, 1], [.6, 1], [.3, 0], [.9, 1], [.4, 1], [.8, 1], [.3, 1], [.5, 1], [.7, 0], [.6, 1], [.2, 1], [.95, 1], [.4, 0]];
function mNode(g, d) {
  const sel = g.sel === d.id, isJack = d.kind === 'jack', ctl = d.kind === 'ctl' || d.kind === 'conv', io = d.kind === 'io';
  const sp = (out, k) => { const [x, y] = mSnd(d, out, k); return `<span class="bport ${out ? 'o' : 'i'}" style="left:${x - d.x - 5}px;top:${y - d.y - 5}px" ${tip(out ? 'Sound out — drag to an input' : 'Sound in — several cables are summed')}></span>`; };
  const cp = [...d.cout.map((n, k) => { const [x, y] = mCout(d, k); return `<span class="mport o" style="left:${x - d.x - 4.5}px;top:${y - d.y - 4.5}px" ${tip(`${n}: a control out — drag it onto any node; let go on the row it moves`)}></span>`; }),
    ...d.cin.map(r => { const [x, y] = mCin(d, r); return `<span class="mport" style="left:${x - d.x - 4.5}px;top:${y - d.y - 4.5}px" ${tip(`${r}: a control in — what lands here moves the row; several are summed`)}></span>`; })].join('');
  const qp = (p, out) => p ? `<span class="qport${out ? ' o' : ''}" style="left:${p[0] - 4.5}px;top:${p[1] - 4.5}px" ${tip(out ? 'MIDI out — drag to a MIDI in' : 'MIDI in — notes and controllers')}></span>` : '';
  const labs = qp(d.mi, false) + qp(d.mo, true) + d.cin.map(r => { const [x, y] = mCin(d, r); return leftIns(d) ? '' : `<span class="mlab" style="left:${x - d.x}px;top:${y - d.y - 11}px">${r}</span>`; }).join('')
    + (isJack && d.cout.length ? d.cout.map((n, k) => { const [, y] = mCout(d, k); return `<span class="mlab" style="left:auto;right:8px;transform:none;top:${y - d.y - 5}px">${n}</span>`; }).join('') : '');
  const body = d.g === 'seq' ? `<span class="mseq">${SEQ.map(([v, on], k) => `<i class="${on ? '' : 'off'}${k === 6 ? ' now' : ''}" style="height:${Math.round(v * 100)}%"></i>`).join('')}</span>`
    : d.g ? glyph(d.g, d.w - 14) : isJack && d.id === 'out' ? '<span class="jm"><i style="width:72%"></i><i style="width:66%"></i></span>' : '';
  const pc = d.builtin ? 'var(--t1)' : ctl ? 'var(--ctl)' : 'var(--t3)';
  return `<div class="bnode${isJack ? ' jackn' : ''}${io ? ' io' : ''}${d.kind === 'route' ? ' route' : ''}${ctl ? ' ctl' : ''}${sel ? ' sel' : ''}" style="left:${d.x}px;top:${d.y}px;width:${d.w}px;height:${d.h}px;--pc:${pc};--io:${d.io || 'var(--line)'}" data-mnode="${d.id}"
    ${tip(`${d.n} — click for its rows below; drag to move it`)}><span class="bn">${esc(d.n)}</span>${d.sub ? `<span class="bsub"${ctl ? ' style="color:var(--ctl)"' : ''}>${esc(d.sub)}</span>` : ''}${body}${labs}
    ${Array.from({ length: d.ins }, (_, k) => sp(false, k)).join('')}${Array.from({ length: d.outs }, (_, k) => sp(true, k)).join('')}${cp}</div>`;
}
const bez = (x1, y1, x2, y2, top) => { const dx = Math.max(28, Math.abs(x2 - x1) / 2), dy = Math.max(30, Math.abs(y2 - y1) / 2);
  const c2 = top ? [x2, y2 - dy] : [x2 - dx, y2]; return { d: `M${x1} ${y1} C${x1 + dx} ${y1} ${c2[0]} ${c2[1]} ${x2} ${y2}`, at: t => { const u = 1 - t;
    return [u ** 3 * x1 + 3 * u * u * t * (x1 + dx) + 3 * u * t * t * c2[0] + t ** 3 * x2, u ** 3 * y1 + 3 * u * u * t * y1 + 3 * u * t * t * c2[1] + t ** 3 * y2]; } }; };
function mCanvas(g) {
  const snd = g.snd.map(([a, ao, b, bi]) => { const [x1, y1] = mSnd(mOf(g, a), true, ao), [x2, y2] = mSnd(mOf(g, b), false, bi), hot = a === g.sel || b === g.sel;
    return `<path d="${bez(x1, y1, x2, y2).d}" fill="none" stroke="${hot ? 'var(--accent)' : 'var(--dim)'}" stroke-width="2.2" opacity="${hot ? 1 : .8}"/>`; }).join('');
  let amts = '';
  const ctl = g.ctl.map(c => { const f = mOf(g, c.f), t = mOf(g, c.t), [x1, y1] = mCout(f, c.o), [x2, y2] = mCin(t, c.r), b = bez(x1, y1, x2, y2, !leftIns(t)), hot = c.f === g.sel || c.t === g.sel;
    if (c.a) { const [ax, ay] = b.at(.6); amts += `<span class="mamt" style="left:${ax}px;top:${ay}px" ${tip(`How far ${f.n} moves ${t.n} › ${c.r} — drag up or down; ⌥-click turns it over`)}>${c.a}</span>`; }
    return `<path d="${b.d}" fill="none" stroke="var(--ctl)" stroke-width="${hot ? 1.8 : 1.2}" stroke-dasharray="${hot ? '' : '5 3'}" opacity="${hot ? 1 : .75}"/>`; }).join('');
  const midi = (g.midi || []).map(([a, b]) => { const f = mOf(g, a), t = mOf(g, b), x1 = f.x + f.mo[0], y1 = f.y + f.mo[1], x2 = t.x + t.mi[0], y2 = t.y + t.mi[1], v = t.mi[1] === 0;
    const d = v ? `M${x1} ${y1} C${x1} ${y1 + 24} ${x2} ${y2 - 24} ${x2} ${y2}` : bez(x1, y1, x2, y2).d;
    return `<path d="${d}" fill="none" stroke="var(--midi)" stroke-width="${a === g.sel || b === g.sel ? 2.4 : 1.8}" stroke-dasharray="1 3" stroke-linecap="round"/>`; }).join('');
  return `<svg class="bcables" width="100%" height="${MOD_H}">${snd}${ctl}${midi}</svg>${g.nodes.map(d => mNode(g, d)).join('')}${amts}`;
}
// the selected node's rows: a row a control moves says what moves it and how far
const MROWS = {
  flt: [['Mode', 'Low pass 24', 0], ['Cutoff', '320 Hz', .3, 'Env 1 +60 % · LFO +20 %'], ['Resonance', '70 %', .7], ['Drive', '20 %', .2], ['Key follow', '50 %', .5]],
  osca: [['Wave', 'Saw', 0], ['Octave', '0', .5], ['Tune', '0 st', .5], ['Fine', '+3 ct', .52], ['Pitch', 'from Keys', .5, 'MIDI to CV › Pitch 1 V/oct'], ['Level', '0.0 dB', .75]],
  oscb: [['Wave', 'Square', .33], ['Octave', '−1', .33], ['Tune', '0 st', .5], ['Width', '50 %', .5], ['Pitch', 'from Keys', .5, 'MIDI to CV › Pitch 1 V/oct'], ['Level', '−4.0 dB', .6]],
  env1: [['Attack', '2 ms', .05], ['Decay', '180 ms', .3], ['Sustain', '20 %', .2], ['Release', '90 ms', .2], ['Velocity', '50 %', .5], ['Gate', 'MIDI to CV', 0, 'MIDI to CV › Gate']],
  env2: [['Attack', '1 ms', .03], ['Decay', '300 ms', .4], ['Sustain', '70 %', .7], ['Release', '120 ms', .25], ['Velocity', '0 %', 0], ['Gate', 'MIDI to CV', 0, 'MIDI to CV › Gate']],
  lfo: [['Shape', 'Triangle', .25], ['Note', '1/8', .45], ['Rate', '—', 0], ['Phase', '0°', 0], ['Restart', 'Each note', .5], ['Fade in', '0 ms', 0], ['Bipolar', 'On', 1]],
  amp: [['Level', '−6.0 dB', .6, 'Env 2 100 % · MIDI to CV › Velocity +40 %'], ['Pan', 'C', .5], ['Curve', 'Exponential', 1]],
  keys: [['Voices', 'Mono', 0], ['Glide', '40 ms', .3], ['Legato', 'On', 1], ['Bend range', '±2 st', .2], ['Priority', 'Last', 0]],
  voices: [['Voices', '1 (mono)', 0], ['Spread', '0 %', 0], ['Detune', '0 ct', 0], ['Steal', 'Oldest', 0]],
  mod1: [['Range', 'Bipolar', 1], ['Smooth', '5 ms', .1], ['Name', 'Mod 1', 0]],
  seq: [['Steps', '16', .5], ['Note', '1/16', .4], ['Swing', '12 %', .12], ['Gate', '60 %', .6], ['Direction', 'Forward', 0], ['Reset', 'Each bar', 0], ['Range', '2 octaves', .5]],
  q: [['Key', 'The song’s (E minor)', 0], ['Notes', 'Scale', 0], ['Octave', '0', .5]],
  cv2m: [['Makes', 'Notes', 0], ['Channel', '1', 0], ['Length', 'From the gate', 0], ['Note', 'from Quantize', .5, 'Quantize › Note'], ['Velocity', 'from Sequencer', .8, 'Sequencer › Value +80 %'], ['Gate', 'from Sequencer', 0, 'Sequencer › Gate']],
  midiout: [['To', 'Bass', 0], ['Or', 'a port, or a plug-in on this patch', 0], ['Channel', 'As sent', 0]],
  midiin: [['From', 'The track’s MIDI input', 0], ['Channel', 'All', 0]],
  ain: [['From', 'EZdrummer 3 (sidechain)', 0], ['Before or after', 'Its fader', 1], ['Gain', '0.0 dB', .75]],
  fol: [['Attack', '5 ms', .1], ['Release', '120 ms', .3], ['Range', '−40 to 0 dB', .5], ['Listens to', 'Level', 0]],
  sh: [['Note', '1/2', .3], ['Smooth', '15 %', .15], ['Range', 'Unipolar', 0]],
};
function mPanel(t, g) {
  const d = mOf(g, g.sel), rows = MROWS[d.id] || [['On', 'On', 1]];
  const gk = d.g === 'seq' ? 'stairs' : d.g;
  const pic = d.id === 'flt' ? mFilterPic() : `<svg class="bipic" viewBox="0 0 300 120">${gk ? `<g transform="translate(14 22)">${glyph(gk, 272, 76).replace('<svg class="mg" width="272" height="76">', '').replace('</svg>', '')}</g>` : ''}<text class="gt" x="10" y="14">${esc(d.n)}</text></svg>`;
  const row = ([n, v, a, by]) => `<div class="param"><span>${n}${by ? `<i class="md">${esc(by)}</i>` : ''}</span><span class="v">${v}</span><div class="g" data-drag="param"><i style="width:${a * 100}%"></i></div></div>`;
  const half = Math.ceil(rows.length / 2);
  return `<div class="bsel"><div class="bsh"><b>${esc(d.n)}</b><span class="k">${d.kind === 'ctl' ? 'control' : d.builtin ? 'built-in' : d.kind === 'jack' ? '' : 'sound'}</span><span class="sp"></span>
    <span class="k">${d.id === 'voices' ? 'everything before it plays once per voice; everything after it, once' : d.id.startsWith('mod') ? 'a Mod out: any automation row in the song can follow it' : d.id === 'midiout' ? 'MIDI out: another track takes it as its MIDI input' : d.id === 'cv2m' ? 'controls in, MIDI out: a pitch and a gate become notes, a value a controller' : d.id === 'keys' ? 'MIDI in, controls out' : d.id === 'fol' ? 'sound in, a control out' : d.kind === 'io' ? 'where the patch meets the track and the song' : 'a row with ◆ is moved by a control cable'}</span></div>
    <div class="mpanel">${pic}<div>${rows.slice(0, half).map(row).join('')}</div><div>${rows.slice(half).map(row).join('')}</div></div></div>`;
}
// the filter: its response, and how far the envelope and the LFO swing the cutoff (the band)
function mFilterPic() {
  const W = 300, H = 120, bot = H - 14, lx = hz => 8 + Math.log2(hz / 20) / Math.log2(1000) * (W - 16), y = db => 16 + (-db / 36) * (bot - 16);
  const resp = fc => { let s = ''; for (let i = 0; i <= 100; i++) { const hz = 20 * 1000 ** (i / 100), r = hz / fc, pk = 9 * Math.exp(-(Math.log2(r) ** 2) / .05), db = -10 * Math.log10(1 + r ** 8) + pk; s += (i ? 'L' : 'M') + lx(hz).toFixed(1) + ' ' + y(Math.max(-36, Math.min(12, db))).toFixed(1); } return s; };
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><rect x="${lx(320)}" y="14" width="${lx(2400) - lx(320)}" height="${bot - 14}" fill="var(--ctl)" opacity=".12"/>
    <path d="${resp(2400)}" fill="none" stroke="var(--ctl)" stroke-width="1" stroke-dasharray="3 3"/><path d="${resp(320)}" fill="none" stroke="var(--accent)" stroke-width="1.8"/>
    <text class="gt" x="${lx(320) + 3}" y="24" style="fill:var(--ctl)">swing: Env 1 + LFO</text><text class="gt" x="${W - 6}" y="12" text-anchor="end">320 Hz → 2.4 kHz</text>${axis(W, H, '20 Hz', '20 kHz')}</svg>`;
}
const MOD_W = 1180;
function modInner(t) {
  const g = t.patch;
  return `<div class="mcanvas" style="height:${MOD_H}px" data-mcanvas="${t.id}">${mCanvas(g)}<div class="bhint"><button class="sbt" data-act="toast" data-v="Adds a node from the palette: Osc, Noise, Filter, Amp, Env, LFO, Random, Sequencer, Quantize, Slew, Math, Voices; MIDI in and out, Audio in and out, MIDI to CV, CV to MIDI, Follower, Pitch; Mod out; any built-in or plug-in">+ Add</button>
    <button class="sbt" data-act="toast" data-v="Fits the whole patch in view">Fit</button><span ${tip('Sound cables are thick and end in circles; control cables are thin, cyan, and end in diamonds on the row they move; MIDI cables are dotted, violet, and end in squares')}>?</span></div></div>${mPanel(t, g)}`;
}
const drawPlugWinBeforeModular = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeModular(p); const t = byId(p.t); if (p.v !== 'inst' || !t.patch) return; // eslint-disable-line no-func-assign
  const d = win.lastElementChild; d.classList.add('bi', 'boardwin'); d.style.width = MOD_W + 'px';
  d.querySelector('.pt .t').textContent = `Modular · ${t.patch.name}`; const b = d.querySelector('.pbody'); b.dataset.mod = t.id; b.innerHTML = modInner(t); };
const refreshMod = tid => win.querySelectorAll(`[data-mod="${tid}"]`).forEach(el => { el.innerHTML = modInner(byId(tid)); });

// moving a node on a grid of 8; a click selects it
let mdrag = null;
win.addEventListener('pointerdown', e => {
  const cv = e.target.closest('.mcanvas'); if (!cv || e.target.closest('button')) return;
  const nd = e.target.closest('[data-mnode]'), port = e.target.closest('.mport, .bport'); const t = byId(cv.dataset.mcanvas), g = t.patch;
  if (port) { toast(port.classList.contains('mport') ? 'A control cable: drag it from a ◆ out onto a node, and let go on the row it should move' : 'A sound cable: drag from an output ● to an input'); e.stopPropagation(); e.preventDefault(); return; }
  if (!nd) return;
  const r = cv.getBoundingClientRect(), sc = r.width / cv.offsetWidth, at = ev => [(ev.clientX - r.left) / sc, (ev.clientY - r.top) / sc], d = mOf(g, nd.dataset.mnode), [px, py] = at(e);
  mdrag = { t, d, at, dx: px - d.x, dy: py - d.y, moved: false }; e.stopPropagation(); e.preventDefault();
}, true);
window.addEventListener('pointermove', e => { if (!mdrag) return; const [px, py] = mdrag.at(e), d = mdrag.d, nx = Math.round((px - mdrag.dx) / 8) * 8, ny = Math.round((py - mdrag.dy) / 8) * 8;
  if (Math.abs(nx - d.x) + Math.abs(ny - d.y) > 4 || mdrag.moved) { mdrag.moved = true; d.x = Math.max(0, Math.min(MOD_W - d.w, nx)); d.y = Math.max(12, Math.min(MOD_H - d.h - 30, ny)); refreshMod(mdrag.t.id); } }, true);
window.addEventListener('pointerup', () => { if (!mdrag) return; const m = mdrag; mdrag = null; if (!m.moved) { m.t.patch.sel = m.d.id; S.msg = `${m.d.n}: its rows under the patch`; render(); } }, true);

// ---------- modulation on an automation row ----------
// a row's modulator: what moves it (an LFO of its own, another track's level, a Modular's Mod out), how far, and its picture in the row
const MODS = {
  lfo: { chip: '∿ 1/2', title: 'an LFO of its own', m: b => 1 - Math.abs(((b * 2) % 1) * 2 - 1) * 2 },
  duck: { chip: '⤓ Drums', title: 'the level of EZdrummer 3', m: b => -Math.exp(-((b * 4) % 1) * 7) },
  chain: { chip: '◆ LFO', title: 'the LFO in the Bass’s chain', m: b => 1 - Math.abs(((b * 4) % 1) * 2 - 1) * 2 },
  sh: { chip: '◆ Mod 1', title: 'Seq Lab › Mod 1', m: b => [.3, -.6, .8, -.2, .5, -.9, .1, .6][Math.floor(b * 2) % 8] },
};
const AUTO_BASS = () => [
  { name: 'Surge XT · Cutoff', unit: ' %', min: 0, max: 100, def: 40, pts: [[2, 30], [9, 30], [13, 62], [18, 62], [20, 40]], mod: { k: 'lfo', depth: 18 } },
  { name: 'Volume', unit: ' dB', min: -24, max: 6, def: -3, pts: [], mod: { k: 'duck', depth: 9 } },
  { name: 'Saturator · Drive', unit: ' %', min: 0, max: 100, def: 40, pts: [], mod: { k: 'sh', depth: 25 } },
];
const drawAutoBeforeModular = drawAuto;
drawAuto = (x, C, r) => { drawAutoBeforeModular(x, C, r); const au = r.au, M = au.mod && MODS[au.mod.k]; if (!M) return; // eslint-disable-line no-func-assign
  const y0 = r.y + 4, y1 = r.y + r.h - 5, vy = v => y1 - (Math.max(au.min, Math.min(au.max, v)) - au.min) / (au.max - au.min) * (y1 - y0), ctl = col('--ctl'), bot = M === MODS.duck;
  const b0 = S.viewStart, b1 = S.viewStart + C.W / PXB, top = [], low = [], wave = [];
  for (let px = 0; px <= C.W; px += 2) { const b = b0 + px / PXB, c = autoValue(au, b); top.push([px, vy(c + (bot ? 0 : au.mod.depth))]); low.push([px, vy(c - au.mod.depth)]); wave.push([px, vy(c + au.mod.depth * M.m(b))]); }
  x.fillStyle = ctl; x.globalAlpha = .13; x.beginPath(); top.forEach(([a, y], i) => i ? x.lineTo(a, y) : x.moveTo(a, y)); low.reverse().forEach(([a, y]) => x.lineTo(a, y)); x.closePath(); x.fill();
  x.globalAlpha = .9; x.strokeStyle = ctl; x.lineWidth = 1; x.beginPath(); wave.forEach(([a, y], i) => i ? x.lineTo(a, y) : x.moveTo(a, y)); x.stroke(); x.globalAlpha = 1; void b1;
};
const subHeaderHTMLBeforeModular = subHeaderHTML;
subHeaderHTML = r => { const h = subHeaderHTMLBeforeModular(r); if (r.kind !== 'auto' || !r.au.mod) return h; const M = MODS[r.au.mod.k], k = `${r.t.id}:${r.i}`; // eslint-disable-line no-func-assign
  return h.replace(/<\/div>$/, `<button class="modchip${S.modPick === k ? ' on' : ''}" data-act="modpick" data-v="${k}" ${tip(`Moved by ${M.title}, ± ${r.au.mod.depth}${r.au.unit.trim() === '%' ? ' %' : r.au.unit} around the curve — click to change`, '', 'automation.modulate')}>${esc(M.chip)}</button></div>`); };
ACT2.modpick = v => { S.modPick = S.modPick === v ? null : v; render(); };
ACT2.modsrc = v => { const [tid, i] = S.modPick.split(':'); AUTO[tid][+i].mod.k = v; S.msg = `Now moved by ${MODS[v].title} (one undo step)`; render(); };
const SHAPE_ICONS = { Sine: 'sine', Triangle: 'tri', Saw: 'saw', Square: 'sq', Random: 'sh' };
function drawModPop() {
  if (!S.modPick) return; const chip = win.querySelector(`[data-act="modpick"][data-v="${S.modPick}"]`); if (!chip) return;
  const [tid, i] = S.modPick.split(':'), au = AUTO[tid][+i], k = au.mod.k, wr = win.getBoundingClientRect(), sc = wr.width / win.offsetWidth, r = chip.getBoundingClientRect();
  const lfo = k === 'lfo', src = (v, n, note) => `<div class="src${k === v ? ' on' : ''}" data-act="modsrc" data-v="${v}">${n}<span class="k">${note}</span></div>`;
  const d = document.createElement('div'); d.className = 'pop modpop'; d.style.left = ((r.left - wr.left) / sc) + 'px'; d.style.top = ((r.bottom - wr.top) / sc + 4) + 'px';
  d.innerHTML = `<h4>${esc(au.name)}<small>moved around its curve</small></h4>
    <div class="seg"><button class="${lfo ? 'on' : ''}" data-act="modsrc" data-v="lfo">LFO</button><button class="${k === 'duck' ? 'on' : ''}" data-act="modsrc" data-v="duck">A track’s level</button><button class="${k === 'sh' || k === 'chain' ? 'on' : ''}" data-act="modsrc" data-v="sh">A mod device</button></div>
    ${lfo ? `<div class="shapes">${Object.entries(SHAPE_ICONS).map(([n, g]) => `<button class="${n === 'Triangle' ? 'on' : ''}" data-act="toast" data-v="${n}" ${tip(n)}>${glyph(g, 26, 14).replace('class="mg"', '')}</button>`).join('')}</div>
      <div class="param"><span>Note</span><span class="v">1/2</span><div class="g"><i style="width:30%"></i></div></div><div class="param"><span>Phase</span><span class="v">0°</span><div class="g"><i style="width:0%"></i></div></div>
      <div class="param"><span>Restart</span><span class="v">Each bar</span><div class="g"><i style="width:50%"></i></div></div>`
    : k === 'duck' ? `${src('duck', 'EZdrummer 3', 'level')}${src('duck2', 'Bass', 'level')}<div class="param"><span>Attack</span><span class="v">5 ms</span><div class="g"><i style="width:10%"></i></div></div><div class="param"><span>Release</span><span class="v">180 ms</span><div class="g"><i style="width:40%"></i></div></div>`
    : `${src('chain', 'Bass › LFO', 'in its chain')}${src('sh', 'Seq Lab › Mod 1', 'Random 1/2')}${src('sh2', 'Seq Lab › Mod 2', 'Sine 2 bars')}${src('sh3', 'Bass › Mod 1', 'not on this track')}`}
    <div class="param"><span>Depth</span><span class="v">± ${au.mod.depth}${au.unit}</span><div class="g" data-drag="param"><i style="width:${au.mod.depth / (au.max - au.min) * 200}%"></i></div></div>
    <div class="foot"><button class="sbt" data-act="toast" data-v="Draws the modulation into the row as points (one undo step)">Write as points</button><button class="sbt" data-act="toast" data-v="Takes the modulation away; the curve stays">Remove</button></div>`;
  d.querySelectorAll('[data-v="duck2"],[data-v="sh2"],[data-v="sh3"]').forEach(el => { el.dataset.act = 'toast'; el.dataset.v = 'Another source of the same kind'; });
  win.appendChild(d);
}
const drawOverlaysBeforeModular = drawOverlays;
drawOverlays = () => { drawOverlaysBeforeModular(); drawModPop(); }; // eslint-disable-line no-func-assign

// ---------- a mod device in the chain ----------
// an LFO (or an envelope follower, a Random, a Sequencer) as a device in a track's chain: no sound of its own, it moves any
// values of the track's chain, its fader, pan and sends; each target with an amount. A row it moves shows it as its source.
const MODDEV_TARGETS = [['Surge XT › Cutoff', '+30 %', .5, .65], ['Saturator › Drive', '+20 %', .5, .6], ['Pan', '−40 %', .3, .5], ['Send → FX', '+15 %', .5, .575]];
function modDevInner(t, i) {
  const W = 280, H = 96, x = b => 8 + b / 2 * (W - 16), y = v => H / 2 - v * (H / 2 - 16);
  let d = ''; for (let k = 0; k <= 160; k++) { const b = k / 80, v = 1 - Math.abs(((b * 4) % 1) * 2 - 1) * 2; d += (k ? 'L' : 'M') + x(b).toFixed(1) + ' ' + y(v).toFixed(1); }
  const pic = `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${H / 2}" y2="${H / 2}" stroke-dasharray="2 3"/><line class="gl" x1="${x(1)}" x2="${x(1)}" y1="10" y2="${H - 12}"/>
    <path d="${d}" fill="none" stroke="var(--ctl)" stroke-width="1.6"/><circle cx="${x(.62)}" cy="${y(1 - Math.abs(((.62 * 4) % 1) * 2 - 1) * 2)}" r="3.5" fill="var(--accent)"/>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">Triangle · 1/4 · restarts each bar</text>${axis(W, H, '', '2 bars')}</svg>`;
  const rows = [['Shape', 'Triangle', .25], ['Note', '1/4', .55], ['Phase', '0°', 0], ['Restart', 'Each bar', .5], ['Fade in', '0 ms', 0], ['Bipolar', 'On', 1]]
    .map(([n, v, a]) => `<div class="param"><span>${n}</span><span class="v">${v}</span><div class="g" data-drag="param"><i style="width:${a * 100}%"></i></div></div>`).join('');
  const mv = MODDEV_TARGETS.map(([n, v, a, b]) => `<div class="mv"><span>${esc(n)}</span><span class="a" ${tip('How far it moves this value — drag; past the middle turns it over')}><i style="left:${Math.min(a, b) * 100}%;width:${Math.abs(b - a) * 100}%"></i></span><span class="v">${v}</span><b data-act="toast" data-v="Stops moving ${esc(n)}" ${tip('Remove')}>×</b></div>`).join('');
  return `${pic}${rows}<div class="mvh">Moves<small>4 values, in step with each other</small></div>${mv}
    <div class="mvadd"><span class="mport o"></span>drag the ◆ onto any value (a panel's row, a plug-in's knob, the fader) <button class="sbt" data-act="toast" data-v="Lists the chain's values, the fader, pan and sends, as automation does">+ Add</button></div>`;
}
const builtinInnerBeforeModDev = builtinInner;
builtinInner = (t, i) => { const f = t.fx[i]; if (f.mod) return modDevInner(t, i); let h = builtinInnerBeforeModDev(t, i); // eslint-disable-line no-func-assign
  if (S.modChain && t.id === 'bass' && f.n === 'Saturator') h = h.replace('<span>Drive</span>', '<span>Drive<i class="md">LFO +20 %</i></span>'); return h; };
const drawPlugWinBeforeModDev = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeModDev(p); const t = byId(p.t), f = p.v !== 'inst' && t.fx[p.v]; if (f && f.mod) { const d = win.lastElementChild; d.classList.add('moddev'); d.style.width = '300px'; } }; // eslint-disable-line no-func-assign

// ---------- states to jump to ----------
const BASS_INST = byId('bass').inst, BASS_INPUT = byId('bass').input, BASS_FX = byId('bass').fx;
function modReset() { const b = byId('bass'); b.inst = BASS_INST; b.input = BASS_INPUT; b.fx = BASS_FX; delete b.patch; delete AUTO.bass; S.modPick = null; S.modChain = false;
  const k = T.findIndex(t => t.id === 'seqlab'); if (k >= 0) T.splice(k, 1); }
for (const k of Object.keys(DEMOS)) { const d = DEMOS[k]; DEMOS[k] = () => { modReset(); d(); }; }
function modWin(tid, msg) { const t = byId(tid); openPlug(tid, 'inst'); S.plugwins[0].x = 40; S.plugwins[0].y = 80; S.sel = new Set([tid]); S.pathSel = new Set([tid]); S.msg = msg; void t; }
DEMOS.modular1 = () => { modReset(); calm(); S.lower = false; const b = byId('bass'); b.inst = 'Modular'; b.patch = PATCH_ACID();
  modWin('bass', 'A Modular on the Bass: two oscillators, a filter swept by an envelope and an LFO, an amp, then a saturator and an echo after the voices. Click a node; drag it'); };
DEMOS.modular2 = () => { modReset(); calm(); S.lower = false; const bi = T.findIndex(t => t.id === 'bass');
  T.splice(bi, 0, { id: 'seqlab', name: 'Seq Lab', c: 5, kind: 'midi', parent: null, input: 'MIDI', inst: 'Modular', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master', patch: PATCH_SEQ() });
  levels.seqlab = levels.seqlab || { l: 0, r: 0, tl: 0 }; byId('bass').input = 'Seq Lab › MIDI';
  modWin('seqlab', 'Seq Lab makes no sound: its sequencer, kept in the song’s key, becomes notes (CV to MIDI) sent out to the Bass; the drums come in as audio and a follower turns them into Mod 1, which ducks the Bass'); };
DEMOS.modauto = () => { modReset(); calm(); S.lower = false; S.autoShown = true; AUTO.bass = AUTO_BASS(); S.sel = new Set(['bass']); S.modPick = 'bass:0';
  S.msg = 'Three rows on the Bass, each moved around its curve: an LFO of its own, the drums’ level (the volume ducks on every kick), and Seq Lab’s Mod 1'; };
DEMOS.modsrc = () => { DEMOS.modauto(); S.modPick = 'bass:2'; S.msg = 'Any Mod out of any Modular in the song can move a row: here Seq Lab’s random steps drive the Saturator'; };
DEMOS.modchain = () => { modReset(); calm(); S.lower = false; S.autoShown = true; S.modChain = true; const b = byId('bass'); b.fx = [{ n: 'LFO', on: true, mod: true }, { n: 'Saturator', on: true }];
  AUTO.bass = AUTO_BASS(); AUTO.bass[0].mod.k = 'chain'; AUTO.bass.length = 1; S.sel = new Set(['bass']);
  openPlug('bass', 0); openPlug('bass', 1); S.plugwins[0].x = 560; S.plugwins[0].y = 70; S.plugwins[1].x = 880; S.plugwins[1].y = 70;
  S.msg = 'An LFO as a device in the Bass’s chain: it moves the cutoff, the drive, the pan and a send together. The Cutoff row shows it as its source, around its own curve'; };
