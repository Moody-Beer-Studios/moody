// The mock of the window, 44: an effect's values played by MIDI (#midilearn). The MIDI button in an effect's bar starts to
// learn: press a value, turn a knob, and the next value waits for the next knob. A bar with two ends takes a knob for
// each, or one for both. A tie catches: the knob does nothing until it passes the value. The little controller beside
// the windows is only here, to have something to turn.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.win .nltag { height: 14px; padding: 0 4px; border-radius: 3px; background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); font: 9.5px/14px var(--f-mono); white-space: nowrap; cursor: pointer; flex: none; }
.win .nltag:hover { background: color-mix(in srgb, var(--accent) 32%, transparent); } .nxr .l .nltag + .nltag { margin-left: -3px; } .nxr:has(.nltag) .sub { display: none; } .win .nxr:has(.nltag) .nxseg button { padding: 0 2px; } .nxr:has(.nltag) .l { gap: 4px; }
.plugwin .pt .nlb { color: var(--dim); } .plugwin .pt .nlb.on { background: var(--accent); color: var(--onink); }
.nxr.nl { cursor: pointer; background: color-mix(in srgb, var(--accent) 7%, transparent); box-shadow: inset 0 -1px var(--panel), inset 0 1px var(--panel); } .nxr.nl:hover { background: color-mix(in srgb, var(--accent) 15%, transparent); }
.nxr.nl.wait, .win .nxbig.wait, .win .nxseg button.wait { box-shadow: inset 0 0 0 1.5px var(--accent); } .nxr.nl .nlw { margin-left: auto; color: var(--accent); font-size: 10.5px; white-space: nowrap; }
.nxr.nl .g b.wait { background: var(--accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 35%, transparent); } .nxr.nl .g i.wait { background: var(--accent); }
.nxr .g em { position: absolute; top: -3px; width: 8px; height: 8px; margin-left: -5px; border-radius: 50%; border: 1.5px solid var(--accent); background: var(--panel); }
.nx3 { grid-template-columns: minmax(0, 1.4fr) minmax(0, 1.05fr) minmax(0, .8fr); }
.nxbig .nltag { margin-left: 8px; display: inline-block; vertical-align: 1px; } .win .nxbig.on .nltag { background: var(--onink); }
.nlpop { width: 250px; padding: 8px 10px; } .nlpop .hd { display: flex; align-items: center; gap: 7px; font-size: 12px; color: var(--text); margin-bottom: 4px; } .nlpop .hd span { color: var(--dim); font-size: 11px; margin-left: auto; }
.win .nlpop .nlft { display: flex; gap: 6px; margin-top: 7px; } .win .nlpop .nlft button { flex: 1; height: 22px; border-radius: 4px; background: var(--btn); color: var(--text); font: 11px var(--f-ui); cursor: pointer; } .win .nlpop .nlft button:hover { background: var(--btnp); }
.nlctl { position: absolute; z-index: 40; right: 16px; top: 96px; width: 330px; padding: 8px 12px 10px; border-radius: 9px; background: #2b2a28; color: #d8d4cc; box-shadow: 0 8px 26px rgba(0,0,0,.35); font: 10px var(--f-ui); user-select: none; }
.nlctl p { margin: 0 0 7px; opacity: .7; } .nlctl .k { display: flex; gap: 14px; align-items: flex-end; } .nlctl .k > div { text-align: center; font: 9.5px var(--f-mono); }
.nlctl .kn { display: block; width: 38px; height: 38px; margin: 0 auto 4px; border-radius: 50%; background: #45423e; border: 2px solid #5d5953; position: relative; cursor: ns-resize; touch-action: none; } .nlctl .kn::after { content: ''; position: absolute; left: 16px; top: 2px; width: 2px; height: 13px; border-radius: 1px; background: #f3efe6; }
.nlctl .pad { display: block; width: 38px; height: 38px; margin: 0 auto 4px; border-radius: 6px; background: #5d5953; cursor: pointer; touch-action: none; } .nlctl .pad.dn { background: var(--accent); }
</style>`);

const NL = { key: null, q: [], at: null, all: false, last: null, ctl: false, knobs: [.5, .5, .5, .5], pop: null };
const nlName = c => c < 100 ? `CC ${c}` : `Note ${c - 100}`; // the mock's knobs are 21 to 24, its pads 136 and 137
const nlTies = f => f.ties || (f.ties = []);
const nlTie = (f, id) => nlTies(f).find(t => t.id === id);

// ---------- the values of an effect that a control can play, by an id: "decay", "cuts.0", "heads.2", an EQ band's "1.f" ----------
function nlIds(f, r) { return r.t === 'cuts' ? (r.one ? ['cuts.0'] : ['cuts.0', 'cuts.1']) : r.t === 'multi' ? r.o.map((_, i) => `${r.k}.${i}`) : [f.n === 'EQ' ? `${f.nx.sel}.${r.k}` : r.k]; }
function nlAll(f) { if (f.n === 'EQ') return nlBand(f, f.nx.sel); return [...(NXFX[f.n].some(r => typeof r === 'string') ? ['big'] : []), ...nxDefs(f.n).filter(r => !r.when || r.when(f.nx)).flatMap(r => nlIds(f, r))]; }
const nlBand = (f, k) => ['f', 'g', 'q'].filter(p => p !== 'g' || eqHas(f.nx.bands[k])).map(p => `${k}.${p}`);
function nlVal(f, id) { // { name, kind, get, set, text }: every value as 0 to 1
  const [k, e] = id.split('.'), v = f.nx, sw = (name, get, set) => ({ name, kind: 'switch', get, set: p => set(p >= .5 ? 1 : 0), text: () => get() ? 'on' : 'off' });
  if (k === 'big') { const n = NXFX[f.n].find(r => typeof r === 'string'); return sw(n, () => v.big ? 1 : 0, x => { v.big = x; }); }
  if (f.n === 'EQ') { const b = v.bands[+k], r = { f: bar('f', 'frequency', 'hz', 20, 20000, 0), g: bar('g', 'gain', 'db', -24, 24, 0), q: bar('q', 'Q', 'q', .1, 18, 1) }[e]; return { name: `Band ${+k + 1} ${r.n}`, kind: 'bar', r, get: () => nxPos(r, b[e]), set: p => { b[e] = nxVal(r, p); }, text: () => NXU[r.u](b[e]) }; }
  const r = nxDefs(f.n).find(x => x.k === k), steps = (o, get, set, txt) => ({ name: r.n, kind: 'choice', n: o.length, get: () => Math.max(0, get()) / (o.length - 1), set: p => set(Math.round(p * (o.length - 1))), text: txt });
  if (r.t === 'cuts') { const w = () => nxPos(r, v.cuts[1]) - nxPos(r, v.cuts[0]), lo = nxPos(r, r.least), hi = nxPos(r, r.most), txt = () => v.cuts.map(NXU.hz).join(' – ');
    if (e === 'b') { const a = () => Math.max(0, lo - w()), b = () => Math.max(a(), Math.min(1 - w(), hi)); return { name: 'Both cuts', kind: 'bar', r, get: () => (nxPos(r, v.cuts[0]) - a()) / (b() - a() || 1), set: p => { const W = w(), x = a() + p * (b() - a()); v.cuts = [nxVal(r, x), nxVal(r, x + W)]; }, text: txt }; }
    return { name: r.one ? 'Listens from' : +e ? 'High cut' : 'Low cut', kind: 'bar', r, get: () => nxPos(r, v.cuts[+e]), set: p => { const c = [...v.cuts], x = nxVal(r, p); c[+e] = +e ? Math.max(x, r.least, c[0] * 1.05) : Math.min(x, r.most, c[1] / 1.05); v.cuts = c; }, text: () => NXU.hz(v.cuts[+e]) }; } // the ends never cross: one waits at the other
  if (r.t === 'multi') return sw(`${r.n} ${r.o[+e]}`, () => v[k][+e], x => { const a = [...v[k]]; a[+e] = x; if (r.none || a.some(Boolean)) v[k] = a; });
  if (r.t === 'sw') return sw(r.n, () => v[k], x => { v[k] = x; });
  if (r.t === 'time' && !v.note) return { name: r.n, kind: 'bar', r, get: () => nxPos(r, v.own), set: p => { v.own = nxVal(r, p); }, text: () => NXU[r.u](v.own) };
  if (r.t === 'time' || r.notes) { const o = Object.keys(NOTE_Q).filter(n => !/64|32 T/.test(n)).sort((a, b) => NOTE_Q[a] - NOTE_Q[b]); return steps(o, () => o.indexOf(v[k]), i => { v[k] = o[i]; }, () => v[k]); }
  if (r.o) return steps(r.o, () => v[k], i => { v[k] = i; }, () => r.o[v[k]]);
  return { name: r.n, kind: 'bar', r, get: () => nxPos(r, v[k]), set: p => { v[k] = nxVal(r, p); }, text: () => NXU[r.u](v[k]) };
}

// ---------- the rows ----------
const nlTag = (key, t) => `<button class="nltag" data-nlt="${t.id}" data-key="${key}" ${tip(`${nlName(t.c)} plays it. Click for how far, and to take it off`)}>${t.id === 'cuts.b' ? '↔ ' : ''}${nlName(t.c)}</button>`;
const nxRowBeforeMidi = nxRow;
nxRow = (r, v, key) => { // eslint-disable-line no-func-assign
  const f = nxOf(key), ids = nlIds(f, r), el = document.createElement('div'); el.innerHTML = nxRowBeforeMidi(r, v, key); const row = el.firstElementChild; if (!row) return '';
  row.dataset.nlr = r.k; row.dataset.nlk = key; const all = r.t === 'cuts' ? [...ids, 'cuts.b'] : ids, ties = all.map(i => nlTie(f, i)).filter(Boolean), nm = row.querySelector('.nm'), g = row.querySelector('.g');
  ties.slice().reverse().forEach(t => nm.insertAdjacentHTML('afterend', f.n === 'EQ' ? nlTag(key, t).replace(/>(CC|Note) /, '>') : nlTag(key, t)));
  if (g) ties.forEach(t => { if (t.off != null && !t.caught) { const w = t.id === 'cuts.b' ? null : t.off; if (w != null) g.insertAdjacentHTML('beforeend', `<em style="left:${w * 100}%"></em>`); } });
  if (NL.key === key) { row.classList.add('nl'); const on = all.includes(NL.at);
    if (on) { row.classList.add('wait'); const b = row.querySelectorAll('.g b'), e = NL.at.split('.')[1]; if (r.t === 'cuts') { if (e === 'b') { row.querySelector('.g i').classList.add('wait'); b.forEach(x => x.classList.add('wait')); } else b[+e]?.classList.add('wait'); } else if (r.t === 'multi') row.querySelectorAll('.nxseg button')[+e].classList.add('wait');
      row.querySelectorAll('.v, .sub, .nxdrop, .nxsw, .nxseg:not(.t)').forEach(x => { if (r.t !== 'multi') x.remove(); }); if (r.t !== 'multi') row.querySelector('.l').insertAdjacentHTML('beforeend', `<span class="nlw">${r.t === 'cuts' && !r.one ? (e === 'b' ? 'both: ' : +e ? 'high end: ' : 'low end: ') : ''}turn a knob</span>`); } }
  return el.innerHTML;
};
const nxInnerBeforeMidi = nxInner;
nxInner = (t, i) => { const f = t.fx[i], key = `${t.id}:${i}`, tie = nlTie(f, 'big'); let h = nxInnerBeforeMidi(t, i); // eslint-disable-line no-func-assign
  if (NL.key === key && NL.at === 'big') h = h.replace('class="nxbig', 'class="wait nxbig'); if (tie) h = h.replace(/(<button class="[^"]*nxbig[^>]*>[^<]*)/, `$1<span class="nltag" data-nlt="big" data-key="${key}">${nlName(tie.c)}</span>`); return h; };
const drawPlugWinBeforeMidi = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeMidi(p); const f = p.v === 'inst' ? null : byId(p.t).fx[p.v]; if (!f || !f.nx) return; // eslint-disable-line no-func-assign
  const chip = win.lastElementChild.querySelector('.pt .chip'); if (chip) chip.insertAdjacentHTML('beforebegin', `<button class="b nlb ${NL.key === p.key ? 'on' : ''}" data-nll="${p.key}" ${tip('Control by MIDI: press a value, turn a knob')}>${ic('midi')}</button>`);
  if (chip && chip.scrollWidth > chip.clientWidth) chip.lastChild.remove(); }; // no room for the track's name: its colour alone
const nlBtn = () => win.querySelectorAll('[data-nll]').forEach(b => b.classList.toggle('on', b.dataset.nll === NL.key));

// ---------- learning ----------
function nlSay() { if (!NL.key) return; const f = nxOf(NL.key); setMsg(NL.at ? `Turn a knob or strike a pad for ${nlVal(f, NL.at).name}; Escape stops` : 'Press a value, then turn a knob for it; Escape stops'); }
function nlLearn(key, ids, all = false) { nlClose(); const was = NL.key; Object.assign(NL, { key, q: ids, at: ids[0] || null, all, last: null }); if (was && was !== key) nxDraw(was); nxDraw(key); nlBtn(); nlSay(); }
function nlStop(msg = '') { const k = NL.key; if (!k) return; Object.assign(NL, { key: null, at: null, q: [], last: null }); nxDraw(k); nlBtn(); setMsg(msg); }
function nlHear(c) { // a control moved while learning: it plays the value that waits, and the next value waits for another
  if (c === NL.last || !NL.at) return; const f = nxOf(NL.key), id = NL.at, also = nlTies(f).find(t => t.c === c && t.id !== id), name = nlVal(f, id).name;
  f.ties = nlTies(f).filter(t => t.id !== id && !(id === 'cuts.b' ? /^cuts\.[01]$/ : /^cuts\.[01]$/.test(id) ? /^cuts\.b$/ : /^$/).test(t.id));
  f.ties.push({ id, c, lo: 0, hi: 1, jump: 0, rev: 0, held: id === 'big' && f.n === 'Stutter' ? 1 : 0, caught: false, off: null });
  NL.last = c; const said = `${nlName(c)} plays ${name}${also ? `, and ${nlVal(f, also.id).name} as before` : ''}`, list = NL.all ? nlAll(f) : NL.q, from = list.indexOf(id === 'cuts.b' ? 'cuts.1' : id), next = list.slice(from + 1).find(i => !nlTie(f, i)) || null;
  if (!next && !NL.all) return nlStop(said); NL.at = next; nxDraw(NL.key); setMsg(next ? `${said}. Next: ${nlVal(f, next).name}` : `${said}. Press another value, or Escape`);
}

// ---------- playing ----------
function nlPlay(c, x, before, down) { // x: the control now, 0 to 1; a pad has x 1 as it is struck and 0 let go
  const pad = c >= 100;
  const learning = NL.key; // the knob just tied plays on, once it catches
  if (learning && c !== NL.last) { if (!pad || down) nlHear(c); return; } if (learning && pad) return;
  byId(NXTID).fx.forEach((f, i) => { if (!f.nx) return; let hit = false;
    (f.ties || []).filter(t => t.c === c).forEach(t => { const v = nlVal(f, t.id), span = q => t.lo + (t.hi - t.lo) * (t.rev ? 1 - q : q), now = v.get();
      if (pad) { if (v.kind === 'switch' && t.held) v.set(down ? 1 : 0); else if (!down) return; else if (v.kind === 'choice') v.set(Math.round(now * (v.n - 1)) + 1 >= v.n ? 0 : (Math.round(now * (v.n - 1)) + 1) / (v.n - 1)); else v.set(Math.abs(now - t.lo) <= Math.abs(now - t.hi) ? t.hi : t.lo); hit = v; return; }
      if (t.endless && v.kind === 'bar') { v.set(clamp(now + (x - before) * (t.hi - t.lo) * (t.rev ? -1 : 1), Math.min(t.lo, now), Math.max(t.hi, now))); t.off = null; hit = v; return; } // steps: on from where it is
      const to = span(x); if (v.kind !== 'bar' || t.jump) { v.set(to); t.caught = true; hit = v; return; }
      if (t.caught && Math.abs(now - t.put) > .004) t.caught = false; // moved with the pointer since: caught again
      if (!t.caught) { const from = span(before); if (Math.abs(now - to) < .012 || (from - now) * (to - now) <= 0) t.caught = true; }
      if (t.caught) { v.set(to); t.put = v.get(); if (Math.abs(t.put - to) > .004) { t.put = v.get(); } t.off = null; } else t.off = to; hit = v; });
    if (hit) { nxDraw(`${NXTID}:${i}`); if (learning) return; const t = f.ties.find(q => q.c === c); setMsg(t.off != null && !t.caught ? `${nlName(c)}: turn it to ${hit.text()} to catch ${hit.name}` : `${nlName(c)}: ${hit.name} ${hit.text()}`); } });
}
function nlController() {
  win.querySelector('.nlctl')?.remove(); if (!NL.ctl) return; const d = document.createElement('div'); d.className = 'nlctl';
  d.innerHTML = `<p>Your controller, here to try it: drag the knobs, press the pads</p><div class="k">${NL.knobs.map((p, i) => `<div><i class="kn" data-nlc="${i}" style="transform:rotate(${-135 + p * 270}deg)"></i>CC ${21 + i}</div>`).join('')}${[36, 37].map(n => `<div><i class="pad" data-nln="${n}"></i>Note ${n}</div>`).join('')}</div>`; win.appendChild(d);
}
const nlTurn = (i, p) => { const was = NL.knobs[i]; NL.knobs[i] = p = clamp(p, 0, 1); const el = win.querySelector(`[data-nlc="${i}"]`); if (el) el.style.transform = `rotate(${-135 + p * 270}deg)`; if (p !== was) nlPlay(21 + i, p, was); };
const renderBeforeMidi = render;
render = () => { renderBeforeMidi(); nlController(); }; // eslint-disable-line no-func-assign

// ---------- how a control plays a value: how far, what way, and what it does when it is somewhere else ----------
function nlClose() { if (NL.pop) { NL.pop.el.remove(); NL.pop = null; } }
function nlPanel(key, id, x, y) {
  nlClose(); nxClose(); closeFloats(); hideTip(); const f = nxOf(key), t = nlTie(f, id), v = nlVal(f, id), el = document.createElement('div'); el.className = 'pop nlpop';
  const say = p => { const w = v.r ? NXU[v.r.u](nxVal(v.r, p)) : ''; return w; }, two = (k, a, b) => `<span class="nxseg"><button class="${t[k] ? '' : 'on'}" data-s="${k}" data-to="0">${a}</button><button class="${t[k] ? 'on' : ''}" data-s="${k}" data-to="1">${b}</button></span>`, line = (n, x2, tt = '') => `<div class="nxr" ${tt && tip(tt)}><div class="l"><span class="nm">${n}</span>${x2}</div></div>`;
  const draw = () => { el.innerHTML = `<div class="hd"><b>${nlName(t.c)}</b> plays ${esc(v.name)}<span>channel 1</span></div>` + (t.c >= 100 ? (v.kind === 'switch' ? line('A press', two('held', 'Turns it over', 'While held')) : line('A press', `<span class="v">${v.kind === 'choice' ? 'the next one' : 'from one end to the other'}</span>`))
    : v.kind !== 'bar' ? '' : (id === 'cuts.b' ? '' : `<div class="nxr" data-reach="1" style="cursor:ew-resize;touch-action:none"><div class="l"><span class="nm">Reach</span><span class="v">${say(t.lo)} – ${say(t.hi)}</span></div><div class="g"><i style="left:${t.lo * 100}%;right:${(1 - t.hi) * 100}%"></i><b style="left:${t.lo * 100}%"></b><b style="left:${t.hi * 100}%"></b></div></div>`)
      + line('Turned right', two('rev', 'Up', 'Down')) + (t.endless ? '' : line('Knob elsewhere', two('jump', 'Catch', 'Jump'), 'Catch: nothing moves until the knob passes the value. Jump: the value goes to the knob at once')) + line('Knob', two('endless', 'Has ends', 'Endless'), 'Found out while it is learnt. Endless: it sends steps, which move the value on from where it is')) + `<div class="nlft"><button data-do="again">Another control…</button><button data-do="off">Take it off</button></div>`; };
  draw(); placeFloat(el, x, y); NL.pop = { el };
  el.addEventListener('pointerdown', e => { e.stopPropagation(); const s = e.target.closest('[data-s]'), b = e.target.closest('[data-do]'), g = e.target.closest('[data-reach]');
    if (s) { t[s.dataset.s] = +s.dataset.to; t.caught = false; return draw(); }
    if (b) { nlClose(); if (b.dataset.do === 'off') { f.ties = f.ties.filter(q => q !== t); setMsg(`${nlName(t.c)} no longer plays ${v.name}`); nxDraw(key); } else nlLearn(key, [id]); return; }
    if (g) { e.preventDefault(); const box = g.querySelector('.g').getBoundingClientRect(), at = q => clamp((q.clientX - box.left) / box.width, 0, 1), end = Math.abs(at(e) - t.lo) < Math.abs(at(e) - t.hi) ? 'lo' : 'hi';
      const mv = q => { t[end] = end === 'lo' ? Math.min(at(q), t.hi - .02) : Math.max(at(q), t.lo + .02); t.caught = false; draw(); }, up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up); } });
  el.addEventListener('click', e => e.stopPropagation());
}
function nlMenu(key, k, e) { // a right click on a row
  nlClose(); nxClose(); closeFloats(); hideTip(); const f = nxOf(key), r = nxRowOf(f, k) || { t: 'big' }, at = nlAt(e), el = document.createElement('div'); el.className = 'pop nxlist';
  const L = r.t === 'cuts' && !r.one ? [[`Control the ${at === 'cuts.1' ? 'high' : 'low'} end by MIDI…`, at === 'cuts.1' ? ['cuts.1'] : ['cuts.0']], ['Both ends, a knob each…', ['cuts.0', 'cuts.1']], ['Both ends together, one knob…', ['cuts.b']]] : [['Control by MIDI…', [at]]];
  const ties = (r.t === 'cuts' ? ['cuts.0', 'cuts.1', 'cuts.b'] : [at]).map(i => nlTie(f, i)).filter(Boolean);
  el.innerHTML = L.map(([n], i) => `<div class="r" data-l="${i}"><span class="c"></span>${n}</div>`).join('') + (ties.length ? '<hr>' + ties.map((t, i) => `<div class="r" data-t="${i}"><span class="c"></span>${nlName(t.c)}: ${nlVal(f, t.id).name}…</div>`).join('') : '');
  const [x, y] = nlXY(e); placeFloat(el, x, y); NL.pop = { el };
  el.addEventListener('pointerover', q => el.querySelectorAll('.r').forEach(l => l.classList.toggle('hi', l === q.target.closest('.r'))));
  el.addEventListener('pointerdown', q => { q.stopPropagation(); q.preventDefault(); const l = q.target.closest('.r'); if (!l) return; if (l.dataset.t) nlPanel(key, ties[+l.dataset.t].id, x, y); else nlLearn(key, L[+l.dataset.l][1]); }); el.addEventListener('click', q => q.stopPropagation());
}
const nlXY = e => { const w = win.getBoundingClientRect(), sc = w.width / win.offsetWidth || 1; return [(e.clientX - w.left) / sc + 2, (e.clientY - w.top) / sc + 2]; };

// What value a press is on, in the rows and in the pictures
function nlAt(e) {
  const big = e.target.closest('.nxbig'); if (big) return 'big'; const h = e.target.closest('[data-nxh]'); if (h) return h.dataset.nxh; const b = e.target.closest('[data-nxb], [data-nxp]'); if (b) return `${b.dataset.nxb ?? b.dataset.nxp}.f`;
  const row = e.target.closest('[data-nlr]'); if (!row) return null; const f = nxOf(row.dataset.nlk), r = nxRowOf(f, row.dataset.nlr), ids = nlIds(f, r);
  if (r.t === 'multi') return ids[+(e.target.closest('[data-nxs]')?.dataset.nxs || 0)];
  if (r.t === 'cuts' && !r.one) { const g = row.querySelector('.g').getBoundingClientRect(), x = e.clientX - g.left, [a, c] = f.nx.cuts.map(q => nxPos(r, q) * g.width); return x > a + 16 && x < c - 16 ? 'cuts.b' : Math.abs(x - a) < Math.abs(x - c) ? 'cuts.0' : 'cuts.1'; }
  return ids[0];
}
document.addEventListener('pointerdown', e => { if (!win.contains(e.target) || (NL.pop && NL.pop.el.contains(e.target))) return;
  const eat = () => { e.stopPropagation(); e.preventDefault(); hideTip(); }, kn = e.target.closest('[data-nlc]'), pad = e.target.closest('[data-nln]');
  if (kn) { eat(); const i = +kn.dataset.nlc, y = e.clientY, x = e.clientX, p = NL.knobs[i], mv = q => nlTurn(i, p + (y - q.clientY + q.clientX - x) / 160), up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up); return; }
  if (pad) { eat(); const c = 100 + +pad.dataset.nln; pad.classList.add('dn'); nlPlay(c, 1, 0, true); window.addEventListener('pointerup', () => { pad.classList.remove('dn'); nlPlay(c, 0, 1, false); }, { once: true }); return; }
  if (e.target.closest('.nlctl')) return; nlClose(); if (e.button) return;
  const b = e.target.closest('[data-nll]'), t = e.target.closest('[data-nlt]');
  if (b) { eat(); if (NL.key === b.dataset.nll) nlStop(); else { nlLearn(b.dataset.nll, [], true); } return; }
  if (t) { eat(); return nlPanel(t.dataset.key, t.dataset.nlt, ...nlXY(e)); }
  if (!NL.key) return; const w = e.target.closest('[data-bi]'); if (!w || w.dataset.bi !== NL.key) return; const id = nlAt(e); if (!id) return;
  eat(); const f = nxOf(NL.key); if (f.n === 'EQ') { f.nx.sel = +id.split('.')[0]; } NL.at = id; NL.all = true; NL.last = null; nxDraw(NL.key); nlSay();
}, true);
document.addEventListener('contextmenu', e => { if (!win.contains(e.target) || e.target.closest('[data-nxb]')) return; const row = e.target.closest('[data-nlr], .nxbig'); if (!row) return; e.preventDefault(); e.stopPropagation(); nlMenu(row.dataset.nlk || row.dataset.key, row.dataset.nlr || 'big', e); }, true);
document.addEventListener('keydown', e => { if (e.key !== 'Escape' || nxOpen || !(NL.key || NL.pop)) return; e.stopPropagation(); e.preventDefault(); if (NL.pop) nlClose(); else nlStop('Learning stopped; what was tied stays'); }, true);

// ---------- the states ----------
function nlDemo(names, msg, ties = {}, then, knobs = [.5, .5, .5, .5]) {
  Object.assign(NL, { key: null, at: null, q: [], last: null }); nlClose(); nxDemo(names, msg, then && (() => { then(); })); NL.ctl = true; NL.knobs = knobs;
  Object.entries(ties).forEach(([i, l]) => { byId(NXTID).fx[i].ties = l.map(([id, c, more]) => ({ id, c, lo: 0, hi: 1, jump: 0, rev: 0, held: 0, caught: false, off: null, ...more })); });
}
const calmBeforeMidi = resetExtras;
resetExtras = () => { calmBeforeMidi(); Object.assign(NL, { key: null, at: null, q: [], ctl: false }); nlClose(); }; // eslint-disable-line no-func-assign
Object.assign(DEMOS, {
  midilearn: () => nlDemo(['Reverb', 'Delay'], '', {}, () => nlLearn('fx:0', ['size'], true)),
  midicuts: () => nlDemo(['Reverb'], '', {}, () => nlLearn('fx:0', ['cuts.0', 'cuts.1'])),
  midiboth: () => nlDemo([['Reverb', { cuts: [250, 2500] }], ['Delay', { cuts: [120, 4000] }]], 'On the Reverb CC 21 moves both ends and keeps their distance; on the Delay CC 22 and CC 23 have an end each', { 0: [['cuts.b', 21, { jump: 1 }]], 1: [['cuts.0', 22, { jump: 1 }], ['cuts.1', 23, { jump: 1 }]] }),
  midieq: () => nlDemo(['EQ'], '', {}, () => nlLearn('fx:0', nlBand(nxOf('fx:0'), 1))),
  midicatch: () => nlDemo(['Delay'], 'CC 21 stands higher than the Feedback: turn it down through the value and it catches', { 0: [['fb', 21, { off: .85 }], ['mix', 22]] }, () => { const t = win.querySelector('[data-nlt="fb"]'); if (t) { const r = t.getBoundingClientRect(), [x, y] = nlXY({ clientX: r.right, clientY: r.top }); nlPanel('fx:0', 'fb', x + 190, y - 20); } }, [.85, .25, .5, .5]),
  midipads: () => nlDemo([['Stutter', {}], 'Reverb', 'Tremolo'], 'Hold the pad Note 36 for the Stutter; Note 37 freezes the Reverb, and lets it go; CC 21 steps through the notes', { 0: [['big', 136, { held: 1 }], ['note', 21]], 1: [['big', 137]], 2: [['mode', 22]] }),
});
