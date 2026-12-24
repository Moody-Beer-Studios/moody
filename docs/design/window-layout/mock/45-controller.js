// The mock of the window, 45: your MIDI controller as a panel (proposal, #controller). A window draws the controller on your
// desk: what each knob and pad plays, where it stands, and it is turned here too. While it is laid out, whatever you touch
// on the real one is drawn next; then it is moved by hand. A control is tied from this side as well: press its name, then
// a setting. The ties are #midilearn's (part 44). The dark controller under the window is only here, to have something to touch.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.owin[data-ow="ctl"] { background: var(--panel); } .owin[data-ow="ctl"] .ot .where { display: none; }
.ctbar { height: 34px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 10px; border-bottom: 1px solid var(--line); font-size: 11px; color: var(--dim); }
.win .ctbar .who { display: inline-flex; align-items: center; gap: 5px; font: 600 12px var(--f-ui); color: var(--text); height: 22px; padding: 0 6px; border-radius: 4px; cursor: pointer; } .win .ctbar .who:hover { background: var(--btnh); }
.ctbar .st { display: inline-flex; align-items: center; gap: 6px; margin-right: auto; } .ctbar .st::before { content: ''; width: 7px; height: 7px; border-radius: 50%; background: var(--play); } .ctbar .st.away::before { background: none; box-shadow: inset 0 0 0 1.5px var(--armed); }
.win .ctbt { height: 22px; padding: 0 9px; border-radius: 4px; background: var(--btn); color: var(--text); font: 11px var(--f-ui); cursor: pointer; white-space: nowrap; } .win .ctbt:hover { background: var(--btnp); } .win .ctbt.on { background: var(--accent); color: var(--onink); }
.ctb { position: relative; margin: 12px; flex: 1; } .ctb.lay { background: radial-gradient(circle at 1px 1px, var(--barline) 1px, transparent 1.2px) 0 0 / 12px 12px; touch-action: none; }
.ctfoot { min-height: 38px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 10px; border-top: 1px solid var(--line); font-size: 11px; color: var(--dim); white-space: nowrap; } .ctfoot .gap { margin-left: auto; } .ctfoot b { color: var(--text); font-weight: 500; }
.ctfoot .nxseg { margin-left: 0; } .win .ctfoot .nxseg button { height: 22px; padding: 0 7px; }
.ct { position: absolute; font-size: 10.5px; line-height: 13px; text-align: center; border-radius: 6px; } .ct svg { display: block; margin: 0 auto; }
.ct .turn { cursor: ns-resize; touch-action: none; } .ct .nm { display: block; border-radius: 3px; cursor: pointer; color: var(--text); touch-action: none; padding: 0 1px; } .ct .nm span { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ct .nm small { display: block; font: 9.5px/12px var(--f-ui); color: var(--faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .ct .nm:hover { background: var(--btn); } .ct .nm.no { color: var(--faint); } .ct .nm.no span { opacity: 0; } .ct:hover .nm.no span, .ctb.tying .nm.no span { opacity: 1; }
.ct.hot small { color: var(--accent); font-family: var(--f-mono); }
.ct.hov { background: color-mix(in srgb, var(--accent) 13%, transparent); } .ct.wait { box-shadow: inset 0 0 0 1.5px var(--accent); }
.ct .pd { position: absolute; inset: 2px; border-radius: 5px; background: var(--btn); cursor: pointer; touch-action: none; display: grid; align-content: center; justify-items: stretch; padding: 0 3px; }
.ct .pd.no { background: color-mix(in srgb, var(--btn) 45%, transparent); } .ct .pd.on { box-shadow: inset 0 -3px var(--c); } .ct .pd.dn { background: var(--c); } .ct .pd.dn * { color: var(--onink) !important; }
.ct .sl { position: absolute; left: 50%; top: 4px; bottom: 4px; width: 18px; margin-left: -9px; border-radius: 4px; background: var(--groove); cursor: ns-resize; touch-action: none; } .ct .sl i { position: absolute; left: 0; right: 0; bottom: 0; border-radius: 4px; background: color-mix(in srgb, var(--c) 55%, transparent); } .ct .sl u { position: absolute; left: -3px; right: -3px; height: 5px; margin-bottom: -2px; border-radius: 2px; background: var(--text); } .ct .sl.nmd { bottom: 28px; } .ct .sl + .nm { position: absolute; left: 0; right: 0; bottom: 0; }
.ct .ky { position: absolute; inset: 2px 0 0; display: flex; } .ct .ky i { flex: 1; background: #e9e6df; border: 1px solid var(--line); border-radius: 0 0 4px 4px; cursor: pointer; touch-action: none; display: flex; align-items: flex-end; justify-content: center; font: 9px/13px var(--f-mono); color: #77736b; } .ct .ky b { position: absolute; top: 0; height: 60%; background: #26241f; border-radius: 0 0 3px 3px; cursor: pointer; touch-action: none; } .ct .ky .dn { background: var(--c); }
.ctb.lay .ct { cursor: move; box-shadow: inset 0 0 0 1px var(--hedge); background: color-mix(in srgb, var(--panel) 85%, transparent); } .ctb.lay .ct > * { pointer-events: none; } .ctb.lay .ct.sel { box-shadow: inset 0 0 0 1.5px var(--accent); background: color-mix(in srgb, var(--accent) 12%, var(--panel)); } .ctb.lay .ct.bad { box-shadow: inset 0 0 0 1.5px var(--armed); }
.ctb.lay .ct .rs { pointer-events: auto; position: absolute; right: -4px; bottom: -4px; width: 10px; height: 10px; border-radius: 3px; background: var(--accent); cursor: nwse-resize; touch-action: none; } .ctb.lay .ct .rs::after { content: ''; position: absolute; inset: -8px; }
.ct.new { animation: ctnew .35s ease-out; } @keyframes ctnew { from { transform: scale(.6); opacity: 0; } } @media (prefers-reduced-motion: reduce) { .ct.new { animation: none; } }
.ctrub { position: absolute; border: 1px solid var(--accent); background: color-mix(in srgb, var(--accent) 12%, transparent); pointer-events: none; }
.ctempty { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 7px; text-align: center; color: var(--dim); font-size: 12px; pointer-events: none; } .ctempty b { font: 600 15px var(--f-ui); color: var(--text); }
.win.cttie .nxr:hover, .win.cttie .nxbig:hover { box-shadow: inset 0 0 0 1.5px var(--accent); cursor: pointer; } .win .nxr.cthov, .win .nxbig.cthov { box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 70%, transparent); }
.ctline { position: absolute; inset: 0; z-index: 60; pointer-events: none; } .ctline path { fill: none; stroke: var(--accent); stroke-width: 2; }
.desk { position: absolute; z-index: 23; width: 600px; height: 262px; border-radius: 12px; background: #2b2a28; color: #d8d4cc; box-shadow: 0 8px 26px rgba(0,0,0,.35); font: 10.5px var(--f-ui); }
.desk > p { position: absolute; left: 14px; top: 9px; margin: 0; opacity: .75; } .win .desk .do { position: absolute; right: 10px; top: 6px; height: 20px; padding: 0 9px; border-radius: 4px; background: #5d5953; color: #f3efe6; font: 11px var(--f-ui); cursor: pointer; } .win .desk .do:hover { background: #77726a; }
.desk i { position: absolute; display: block; touch-action: none; } .desk .kn { width: 32px; height: 32px; border-radius: 50%; background: #45423e; border: 2px solid #5d5953; box-sizing: border-box; cursor: ns-resize; } .desk .kn::after { content: ''; position: absolute; left: 13px; top: 2px; width: 2px; height: 10px; border-radius: 1px; background: #f3efe6; }
.desk .pa { width: 50px; height: 28px; border-radius: 5px; background: #5d5953; cursor: pointer; } .desk .pa.dn, .desk .wk.dn, .desk .bk.dn { background: var(--accent); }
.desk .stp { width: 18px; height: 76px; border-radius: 4px; background: #171614; cursor: ns-resize; } .desk .stp::after { content: ''; position: absolute; left: 3px; right: 3px; height: 3px; border-radius: 2px; background: #f3efe6; bottom: var(--p); }
.desk .wk { top: 186px; height: 66px; border-radius: 0 0 4px 4px; background: #e9e6df; border: 1px solid #2b2a28; box-sizing: border-box; cursor: pointer; } .desk .bk { top: 186px; height: 40px; border-radius: 0 0 3px 3px; background: #171614; cursor: pointer; }
.win .desk .bank { position: absolute; left: 14px; top: 128px; width: 62px; height: 22px; border-radius: 4px; background: #45423e; color: #d8d4cc; font: 10px var(--f-ui); cursor: pointer; } .win .desk .bank:hover { background: #5d5953; }
</style>`);

const CTU = 12, CTW = 48, CTH = 27; // the grid's step in points, and the panel in steps
const CTSIZE = { knob: [5, 6], fader: [4, 11], strip: [4, 12], pad: [5, 4], button: [4, 3], keys: [CTW, 7] };
const CTKIND = { knob: 'Knob', fader: 'Fader', strip: 'Strip', pad: 'Pad', button: 'Button', keys: 'Keys' };
const ctTurns = k => k === 'knob' || k === 'fader' || k === 'strip';
// the mock's numbers: knobs CC 14 to 29, strips CC 1 and 2, pads notes 36 to 51, the two knobs' press notes 30 and 31, keys 48 to 72 (as 248 to 272)
const ctMini = () => [2, 1].map((c, i) => ({ k: 'strip', c, x: i * 4, y: 0, w: 4, h: 20 }))
  .concat(Array.from({ length: 16 }, (_, i) => ({ k: 'knob', c: 14 + i, x: 8 + i % 8 * 5, y: i < 8 ? 0 : 6, w: 5, h: 6, press: i % 8 ? 0 : 130 + i / 8 })))
  .concat(Array.from({ length: 16 }, (_, i) => ({ k: 'pad', c: 136 + i, x: 8 + i % 8 * 5, y: i < 8 ? 12 : 16, w: 5, h: 4 }))).concat([{ k: 'keys', c: 248, n: 25, x: 0, y: 20, w: 48, h: 7 }]);
const CT = { L: [], lay: false, tie: null, run: false, sel: new Set(), hw: {}, dn: new Set(), hot: null, hov: null, away: false, desk: false, bank: 0, row: false, keys: 0, last: null, name: 'MiniLab II', auto: 0, fresh: null };
const ctHw = c => CT.hw[c] ?? (c === 2 ? .5 : c === 1 ? 0 : .5), ctIt = c => CT.L.find(i => i.c === c), ctCol = () => tcol(byId(NXTID));
const ctNote = n => ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'][n % 12] + (Math.floor(n / 12) - 1);
const ctSays = i => i.k === 'keys' ? `${ctNote(i.c - 200)} to ${ctNote(i.c - 201 + i.n)}` : i.c == null ? 'Touch the real one' : i.c === 2 ? 'Pitch bend' : nlName(i.c);

// ---------- what a control plays: the ties of #midilearn, read from its side ----------
const ctTies = c => c == null ? [] : byId(NXTID).fx.flatMap((f, i) => f.nx ? (f.ties || []).filter(t => t.c === c).map(t => ({ t, f, key: `${NXTID}:${i}`, v: nlVal(f, t.id) })) : []);
const ctPos = ({ t, v }) => { const p = clamp((v.get() - t.lo) / (t.hi - t.lo || 1), 0, 1); return t.rev ? 1 - p : p; };
function ctScreen(c, p) { // turned on the screen: the value moves, and the real knob has to catch it again
  ctTies(c).forEach(({ t, key, v }) => { v.set(t.lo + (t.hi - t.lo) * (t.rev ? 1 - p : p)); const h = ctHw(c), q = t.lo + (t.hi - t.lo) * (t.rev ? 1 - h : h); t.caught = CT.away || Math.abs(h - p) < .012; t.put = v.get(); t.off = t.caught ? null : q; nxDraw(key); setMsg(`${v.name} ${v.text()}`); });
}
function ctReal(c, p) { // the real one, turned
  const it = ctIt(c), was = ctHw(c); if (p === was) return; if (CT.lay) { CT.hw[c] = clamp(p, 0, 1); return ctTouch(c); }
  if (CT.tie != null && CT.tie !== c && it) { CT.tie = c; ctAsk(); }
  if (it && it.steps && !NL.key) { ctTies(c).forEach(({ t, key, v }) => { v.set(clamp(v.get() + (p - was) * (t.hi - t.lo) * (t.rev ? -1 : 1), Math.min(t.lo, t.hi), Math.max(t.lo, t.hi))); t.caught = true; t.off = null; nxDraw(key); setMsg(`${nlName(c)}: ${v.name} ${v.text()}`); }); CT.hw[c] = p - Math.floor(p); }
  else { CT.hw[c] = p = clamp(p, 0, 1); nlPlay(c, p, was); }
  ctHot(c);
}
function ctStrike(c, down) { // a pad, a key, a knob's press; from the desk or on the screen
  if (down) CT.dn.add(c); else CT.dn.delete(c);
  if (CT.lay) { if (down) ctTouch(c); return ctSync(); }
  if (c < 200 && down && CT.tie != null && CT.tie !== c && ctIt(c)) { CT.tie = c; ctAsk(); }
  if (c >= 200) { if (down) setMsg(`${ctNote(c - 200)}: plays the armed track`); } else if (ctTies(c).length || NL.key) nlPlay(c, down ? 1 : 0, down ? 0 : 1, down); else if (down) setMsg(c >= 136 ? `${nlName(c)}: plays the armed track, as a pad that is tied to nothing does` : 'The knob’s press plays nothing yet');
  ctSync();
}
let ctHotT = 0;
function ctHot(c) { CT.hot = c; ctSync(); clearTimeout(ctHotT); ctHotT = setTimeout(() => { CT.hot = null; ctSync(); }, 1400); }

// ---------- the drawing ----------
function ctDial(p, off, col) {
  const at = (q, r) => { const a = (-135 + q * 270 - 90) * Math.PI / 180; return [18 + r * Math.cos(a), 18 + r * Math.sin(a)].map(x => x.toFixed(1)).join(' '); }, arc = q => `M${at(0, 15)}A15 15 0 ${q * 270 > 180 ? 1 : 0} 1 ${at(q, 15)}`;
  return `<svg width="36" height="36" viewBox="0 0 36 36"><path d="${arc(1)}" fill="none" stroke="var(--btn)" stroke-width="3" stroke-linecap="round"/>${col && p > .004 ? `<path d="${arc(p)}" fill="none" stroke="${col}" stroke-width="3" stroke-linecap="round"/>` : ''}<circle cx="18" cy="18" r="10.5" fill="${col ? 'var(--btnp)' : 'var(--btn)'}"/><path d="M${at(p, 4)}L${at(p, 9.5)}" stroke="${col ? 'var(--text)' : 'var(--faint)'}" stroke-width="2" stroke-linecap="round"/>${off == null ? '' : `<circle cx="${at(off, 15).split(' ')[0]}" cy="${at(off, 15).split(' ')[1]}" r="3.4" fill="var(--panel)" stroke="var(--accent)" stroke-width="1.6"/>`}</svg>`;
}
function ctName(it, T) {
  const one = T[0]; if (!one && CT.lay) return `<span class="nm"><span>&nbsp;</span><small>${it.c == null ? '?' : ctSays(it)}</small></span>`; if (!one) return `<span class="nm no" data-ctn="${it.c}" ${CT.lay ? '' : tip('Press, then press a setting: it plays that. Or drag this name onto the setting')}><span>${CT.tie === it.c ? 'waits' : 'tie…'}</span><small>&nbsp;</small></span>`;
  const more = T.length - 1, hot = CT.hot === it.c;
  return `<span class="nm" data-ctn="${it.c}" ${tip(T.map(x => `${x.f.n}: ${x.v.name} ${x.v.text()}`).join(', ') + ' · click for how far, and to take it off')}><span>${esc(one.t.id === 'cuts.b' ? '↔ Cuts' : one.v.name)}</span><small>${hot ? esc(one.v.text()) : esc(one.f.n) + (more ? ` +${more}` : '')}</small></span>`;
}
function ctDraw(it) {
  const T = ctTies(it.c), one = T[0], col = one ? ctCol() : null, i = CT.L.indexOf(it), sel = CT.lay && CT.sel.has(it); let h = '';
  const p = one && one.v.kind !== 'switch' ? ctPos(one) : one ? one.v.get() : ctHw(it.c), hw = one && one.v.kind === 'bar' && !it.steps && !CT.away && !CT.lay && Math.abs(ctHw(it.c) - p) > .012 ? ctHw(it.c) : null;
  if (it.k === 'knob') h = `<div class="turn" data-ctt="${it.c}" ${tip(it.press ? 'Drag up or down. A click presses it, as the real one' : 'Drag up or down')}>${ctDial(p, hw, col)}</div>${ctName(it, T)}`;
  else if (it.k === 'fader' || it.k === 'strip') { const pitch = it.c === 2 && !one; h = `<div class="sl ${pitch ? '' : 'nmd'}" data-ctt="${it.c}" ${tip(pitch ? 'Pitch bend: springs back' : 'Drag up or down')}>${col ? `<i style="height:${p * 100}%"></i>` : ''}<u style="bottom:${(p * 100).toFixed(1)}%"></u></div>${pitch ? '' : ctName(it, T).replace('tie…', it.c === 1 ? 'Mod' : 'tie…').replace(/class="nm no"( data-ctn="1")/, 'class="nm no mod"$1')}`; }
  else if (it.k === 'keys') { const W = [], B = []; let w = 0; for (let n = it.c; n < it.c + it.n; n++) if ([1, 3, 6, 8, 10].includes((n - 200) % 12)) B.push([n, w]); else { W.push(n); w++; }
    h = `<div class="ky">${W.map(n => `<i class="${CT.dn.has(n) ? 'dn' : ''}" data-cts="${n}">${(n - 200) % 12 ? '' : ctNote(n - 200)}</i>`).join('')}${B.map(([n, x]) => `<b class="${CT.dn.has(n) ? 'dn' : ''}" data-cts="${n}" style="left:${(x - .3) / w * 100}%;width:${.6 / w * 100}%"></b>`).join('')}</div>`; }
  else h = `<div class="pd ${one ? '' : 'no'} ${one && one.v.kind === 'switch' && one.v.get() ? 'on' : ''} ${CT.dn.has(it.c) ? 'dn' : ''}" data-cts="${it.c}">${it.c == null ? '' : ctName(it, T)}</div>`;
  const cls = [CT.tie === it.c && it.c != null ? 'wait' : '', !CT.lay && CT.hov === it.c && one ? 'hov' : '', CT.hot === it.c ? 'hot' : '', sel ? 'sel' : '', it.bad ? 'bad' : '', CT.fresh === it ? 'new' : ''].join(' ');
  return `<div class="ct ${cls}" data-cti="${i}" style="--c:${ctCol()};left:${it.x * CTU}px;top:${it.y * CTU}px;width:${it.w * CTU}px;height:${it.h * CTU}px">${h}${sel && CT.sel.size === 1 ? '<span class="rs"></span>' : ''}</div>`;
}
const ctSeg = (o, on, d) => `<span class="nxseg">${o.map(([v, n]) => `<button class="${v === on ? 'on' : ''}" data-ctf="${d}" data-v="${v}">${n}</button>`).join('')}</span>`, ctBt = (n, d, on = false, t = '') => `<button class="ctbt ${on ? 'on' : ''}" data-ctf="${d}" ${t && tip(t)}>${n}</button>`;
function ctFoot() {
  if (!CT.lay) { const n = CT.L.filter(i => i.k !== 'keys' && ctTies(i.c).length).length, open = CT.L.filter(i => i.k === 'knob' && !ctTies(i.c).length).length; return CT.tie != null ? `<b>Press a setting</b> in an effect’s window, or touch another control<span class="gap"></span>${ctBt('Stop', 'stop')}` : `${n} control${n === 1 ? '' : 's'} play${n === 1 ? 's' : ''} this project · ${open} knob${open === 1 ? '' : 's'} free`; }
  const s = [...CT.sel], one = s.length === 1 && s[0];
  if (CT.keys) return `<b>${CT.keys === 1 ? 'Press the lowest key' : 'Now the highest'}</b><span class="gap"></span>${ctBt('Cancel', 'keys')}`;
  if (one) return `<b>${ctSays(one)}</b>${one.k === 'keys' ? '' : ctSeg((ctTurns(one.k) ? ['knob', 'fader', 'strip'] : ['pad', 'button']).map(k => [k, CTKIND[k]]), one.k, 'kind')}${one.k === 'knob' ? ctSeg([['0', 'Has ends'], ['1', 'Turns on and on']], one.steps ? '1' : '0', 'steps') : ''}<span class="gap"></span>${ctBt('Remove', 'rm')}`;
  if (s.length) return `<b>${s.length} controls</b><span class="gap"></span>${ctBt('In one row', 'line')}${ctBt('Remove', 'rm')}`;
  if (CT.L.length && CT.last) return `Touch the next one${CT.row ? ': it starts a row' : ''}<span class="gap"></span>${ctBt('New row ⏎', 'row', CT.row)}${ctBt('Keys…', 'keys', false, 'Press the lowest key, then the highest')}`;
  return `Add by hand${['knob', 'fader', 'pad', 'button', 'strip'].map(k => ctBt(CTKIND[k], 'add:' + k)).join('')}<span class="gap"></span>${ctBt('Keys…', 'keys', false, 'Press the lowest key, then the highest')}`;
}
const ctBody = () => `<div class="ctbar"><button class="who" data-ctf="who">${esc(CT.name)}${ic('down', 's12')}</button><span class="st ${CT.away ? 'away' : ''}">${CT.away ? 'not connected: play it here' : 'connected'}</span>${CT.lay ? '' : ctBt('Tie knobs', 'tie', CT.run, 'Knob after knob: each press on a setting ties it to the knob that waits')}${ctBt(CT.lay ? 'Done' : 'Lay out', 'lay', CT.lay, CT.lay ? '' : 'Touch the real one to add to it, or drag what is here')}</div>
  <div class="ctb ${CT.lay ? 'lay' : ''} ${CT.tie != null ? 'tying' : ''}">${CT.L.map(ctDraw).join('')}${CT.lay && !CT.L.length ? '<div class="ctempty"><b>Touch every control once, row by row</b><span>Turn a knob, press a pad: each is drawn as you touch it.<br>Enter starts a new row.</span></div>' : ''}</div><div class="ctfoot">${ctFoot()}</div>`;
function ctSync() {
  const o = win.querySelector('.owin[data-ow="ctl"] .ob'); if (!o) return; o.innerHTML = ctBody(); CT.fresh = null; win.classList.toggle('cttie', CT.tie != null); ctMark();
  win.querySelectorAll('.desk [data-dk]').forEach(k => { const c = +k.dataset.dk; if (k.classList.contains('kn')) k.style.transform = `rotate(${-135 + ctHw(c) * 270}deg)`; else if (k.classList.contains('stp')) k.style.setProperty('--p', `${4 + ctHw(c) * 88}%`); else k.classList.toggle('dn', CT.dn.has(c + (k.classList.contains('pa') ? CT.bank * 8 : 0))); });
}
function ctMark() { // the row that the control under the pointer plays, and the other way round
  win.querySelectorAll('.cthov').forEach(x => x.classList.remove('cthov')); if (CT.hov == null || CT.lay) return;
  ctTies(CT.hov).forEach(({ t, f, key }) => { const k = t.id.split('.'); (t.id === 'big' ? win.querySelector(`.nxbig[data-key="${key}"]`) : win.querySelector(`[data-nlk="${key}"][data-nlr="${f.n === 'EQ' ? k[1] : k[0]}"]`))?.classList.add('cthov'); });
}
function ctDesk() {
  if (!CT.desk) return; const d = document.createElement('div'); d.className = 'desk'; d.style.cssText = 'left:16px;top:574px'; const wk = 572 / 15; let w = 0, keys = '', blacks = '';
  for (let n = 248; n <= 272; n++) if ([1, 3, 6, 8, 10].includes((n - 200) % 12)) blacks += `<i class="bk" data-dk="${n}" style="left:${14 + (w - .3) * wk}px;width:${.6 * wk}px"></i>`; else keys += `<i class="wk" data-dk="${n}" style="left:${14 + w++ * wk}px;width:${wk}px"></i>`;
  d.innerHTML = `<p>Stands in for the MiniLab on your desk: touch it</p>${CT.lay ? '<button class="do" data-ctauto="1">Touch it all for me</button>' : ''}${[2, 1].map((c, i) => `<i class="stp" data-dk="${c}" style="left:${20 + i * 32}px;top:40px"></i>`).join('')}<button class="bank" data-ctbank="1">${CT.bank ? 'Pads 9–16' : 'Pads 1–8'}</button>
    ${Array.from({ length: 16 }, (_, i) => `<i class="kn" data-dk="${14 + i}" style="left:${106 + i % 8 * 60}px;top:${i < 8 ? 32 : 74}px"></i>`).join('')}${Array.from({ length: 8 }, (_, i) => `<i class="pa" data-dk="${136 + i}" style="left:${97 + i * 60}px;top:124px"></i>`).join('')}${keys}${blacks}`;
  win.appendChild(d);
}
const drawWindowsBeforeCtl = drawWindows;
drawWindows = () => { drawWindowsBeforeCtl(); if (!S.task.ctl) return; owin('ctl', 'Controller', S.task.ctl, CTW * CTU + 26, CTH * CTU + 124, ctBody(), 'task'); ctDesk(); ctSync(); }; // eslint-disable-line no-func-assign
const refreshBuiltinBeforeCtl = refreshBuiltin;
refreshBuiltin = (t, i) => { refreshBuiltinBeforeCtl(t, i); if (S.task.ctl) ctSync(); }; // eslint-disable-line no-func-assign

// ---------- laying it out: what you touch is drawn next, or chosen when it is there ----------
const ctHit = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const ctEnd = (L = CT.L) => L.reduce((m, i) => Math.max(m, i.y + i.h), 0);
function ctTouch(c) {
  if (c >= 200) { if (!CT.keys) { const k = CT.L.find(i => i.k === 'keys'); if (k) CT.sel = new Set([k]); else setMsg('Keys… draws the keyboard: the lowest key, then the highest'); return ctSync(); }
    if (CT.keys === 1) { CT.keys = c; return ctSync(); } const lo = Math.min(CT.keys, c), n = Math.abs(CT.keys - c) + 1, w = Math.max(20, ...CT.L.map(i => i.x + i.w)); CT.keys = 0; CT.L = CT.L.filter(i => i.k !== 'keys'); const y = Math.min(ctEnd(), CTH - 7); return ctPut({ k: 'keys', c: lo, n, x: 0, y, w: Math.min(w, CTW), h: 7 }, `${n} keys, ${ctNote(lo - 200)} to ${ctNote(lo - 201 + n)}`); }
  if (c === 130 || c === 131) { const k = ctIt(c - 116 + (c === 131 ? 7 : 0)); if (k) { k.press = c; setMsg('This knob is pressed too'); } return; }
  const it = ctIt(c); if (it) { if (CT.last !== c) { CT.sel = new Set([it]); ctSync(); } return; }
  const one = CT.sel.size === 1 && [...CT.sel][0]; if (one && one.c == null && ctTurns(one.k) === c < 100) { one.c = c; CT.last = c; setMsg(`${ctSays(one)} is this ${CTKIND[one.k].toLowerCase()}`); return ctSync(); } // drawn by hand, and it waited for this
  const k = c === 1 || c === 2 ? 'strip' : c < 100 ? 'knob' : 'pad', [w, h] = CTSIZE[k];
  if (k === 'strip') { const n = CT.L.filter(i => i.k === 'strip').length; CT.L.forEach(i => { if (i.k !== 'strip') i.x = Math.min(i.x + w, CTW - i.w); }); return ctPut({ k, c, x: n * w, y: 0, w, h: Math.max(h, ctEnd(CT.L.filter(i => i.k !== 'keys' && i.k !== 'strip'))) }, 'A strip stands at the left'); }
  const last = ctIt(CT.last), left = Math.min(...CT.L.filter(i => i.k !== 'keys' && i.k !== 'strip').map(i => i.x), CT.L.length ? 99 : 0), fresh = !last || CT.row || last.k !== k || last.x + last.w + w > CTW;
  ctPut({ k, c, w, h, x: fresh ? (left === 99 ? 0 : left) : last.x + last.w, y: fresh ? ctEnd(CT.L.filter(i => i.k !== 'keys' && i.k !== 'strip')) : last.y }, `${ctSays({ k, c })}: a ${CTKIND[k].toLowerCase()}`);
}
function ctPut(it, msg) { if (it.y + it.h > CTH) return setMsg('No room under this: take something away, or make it smaller'); CT.L.push(it); CT.last = it.c; CT.row = false; CT.sel = new Set(); CT.fresh = it; setMsg(msg); ctSync(); }
function ctAuto() { // the whole MiniLab, touched one after the other
  const id = ++CT.auto, q = [], knob = c => () => { CT.hw[c] = .15 + (c * .37) % .7; ctTouch(c); }, pad = c => () => { CT.dn.add(c); ctTouch(c); setTimeout(() => { CT.dn.delete(c); if (CT.auto === id) ctSync(); }, 110); }, row = () => { CT.row = true; ctSync(); };
  CT.L = []; CT.last = null; CT.sel = new Set(); CT.keys = 0; CT.row = false; CT.bank = 0;
  for (let i = 0; i < 8; i++) q.push(knob(14 + i)); q.push(row); for (let i = 8; i < 16; i++) q.push(knob(14 + i)); for (let i = 0; i < 8; i++) q.push(pad(136 + i)); q.push(() => { CT.bank = 1; row(); }); for (let i = 8; i < 16; i++) q.push(pad(136 + i));
  q.push(knob(2), knob(1), () => { CT.hw[2] = .5; CT.hw[1] = 0; CT.keys = 1; ctSync(); }, pad(248), pad(272), () => { ctTouch(130); ctTouch(131); CT.last = null; setMsg('There it is. Drag anything to move it; Done when it looks like yours'); ctSync(); });
  const step = () => { if (CT.auto !== id || !S.task.ctl || !CT.lay) return; q.shift()(); if (q.length) setTimeout(step, 150); }; step();
}

// ---------- tying from this side ----------
function ctAsk() { const it = ctIt(CT.tie); if (it) setMsg(`${ctSays(it)} waits: press a setting in an effect’s window; Escape stops`); ctSync(); }
function ctStop() { CT.tie = null; CT.run = false; setMsg(''); ctSync(); }
function ctBind(c, key, id) {
  const f = nxOf(key), also = nlTies(f).find(t => t.id === id), it = ctIt(c), v = nlVal(f, id);
  if (id === 'cuts.b') f.ties = nlTies(f).filter(t => !/^cuts/.test(t.id)); else f.ties = nlTies(f).filter(t => t.id !== id && !(/^cuts/.test(id) && t.id === 'cuts.b'));
  const h = ctHw(c), pad = c >= 100; f.ties.push({ id, c, lo: 0, hi: 1, jump: 0, rev: 0, held: id === 'big' && f.n === 'Stutter' ? 1 : 0, caught: false, off: !pad && v.kind === 'bar' && !(it && it.steps) && !CT.away ? h : null });
  let next = null; if (CT.run) next = CT.L.filter(i => i.k === it.k).sort((a, b) => a.y - b.y || a.x - b.x).find((i, n, A) => n > A.indexOf(it) && !ctTies(i.c).length); CT.tie = next ? next.c : null; if (!next) CT.run = false;
  nxDraw(key); ctHot(c); setMsg(`${ctSays(it)} plays the ${f.n}’s ${v.name}${also && also.c !== c ? `, in place of ${nlName(also.c)}` : ''}${next ? `. ${ctSays(next)} waits` : ''}`);
}
const ctXY = e => nlXY(e);
function ctMenu(c, e) { // what a control plays: one opens its panel, several are a list first
  const T = ctTies(c), [x, y] = ctXY(e), show = o => { if (!S.plugwins.some(p => p.key === o.key)) { const [t, i] = o.key.split(':'); openPlug(t, +i); render(); } nlPanel(o.key, o.t.id, x, y); };
  if (T.length === 1) return show(T[0]); ctPop([...T.map(o => [`${o.f.n}: ${o.v.name}…`, () => show(o)]), null, ['Play another setting too…', () => { CT.tie = c; ctAsk(); }]], x, y);
}
function ctPop(L, x, y) {
  nlClose(); nxClose(); closeFloats(); hideTip(); const el = document.createElement('div'); el.className = 'pop nxlist'; el.innerHTML = L.map((l, i) => l ? `<div class="r" data-i="${i}"><span class="c">${l[2] ? '✓' : ''}</span>${esc(l[0])}</div>` : '<hr>').join(''); placeFloat(el, x, y); NL.pop = { el };
  el.addEventListener('pointerover', q => el.querySelectorAll('.r').forEach(l => l.classList.toggle('hi', l === q.target.closest('.r'))));
  el.addEventListener('pointerdown', q => { q.stopPropagation(); q.preventDefault(); const l = q.target.closest('.r'); if (l) { nlClose(); L[+l.dataset.i][1](); } }); el.addEventListener('click', q => q.stopPropagation());
}

// ---------- the pointer ----------
const ctFollow = (mv, up = () => {}) => { const end = q => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end); up(q); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end); };
const ctScale = () => win.getBoundingClientRect().width / win.offsetWidth || 1;
function ctDo(d, v, e) { // the buttons of the bar and the foot
  const [a, k] = d.split(':'), one = CT.sel.size === 1 && [...CT.sel][0];
  if (a === 'who') return ctPop([[CT.name, () => {}, 1], ['A new controller…', () => { CT.name = 'My controller'; CT.L = []; CT.last = null; CT.lay = true; CT.sel = new Set(); render(); }], null, ['Save as a file…', () => setMsg('Saves the drawing, for another computer or another person')], ['Open a file…', () => setMsg('Opens a drawing somebody saved')]], ...ctXY(e));
  if (a === 'lay') { CT.lay = !CT.lay; CT.tie = null; CT.run = false; CT.sel = new Set(); CT.keys = 0; CT.last = null; CT.auto++; setMsg(CT.lay ? 'Drag to move, drag around several to choose them. Touch the real one to find a control, or to add it' : ''); return render(); }
  if (a === 'tie') { if (CT.run) return ctStop(); const f = CT.L.filter(i => i.k === 'knob').sort((p, q) => p.y - q.y || p.x - q.x).find(i => !ctTies(i.c).length); if (!f) return setMsg('Every knob plays something already'); CT.run = true; CT.tie = f.c; return ctAsk(); }
  if (a === 'stop') return ctStop(); if (a === 'row') { CT.row = !CT.row; return ctSync(); } if (a === 'keys') { CT.keys = CT.keys ? 0 : 1; CT.sel = new Set(); return ctSync(); }
  if (a === 'rm') { CT.L = CT.L.filter(i => !CT.sel.has(i)); CT.sel = new Set(); return ctSync(); }
  if (a === 'kind') { one.k = v; const o = { ...one }; [one.w, one.h] = CTSIZE[v]; if (one.y + one.h > CTH) one.y = CTH - one.h; if (CT.L.some(i => i !== one && ctHit(i, one))) { one.w = o.w; one.h = o.h; } return ctSync(); }
  if (a === 'steps') { one.steps = +v; setMsg(+v ? 'It sends steps: it never has to catch, and has no place of its own' : 'It sends where it stands'); return ctSync(); }
  if (a === 'line') { const L = [...CT.sel].sort((p, q) => p.x - q.x), y = Math.min(...L.map(i => i.y)); let x = L[0].x; const was = L.map(i => [i.x, i.y]); L.forEach(i => { i.y = y; i.x = x; x += i.w; }); if (x > CTW || CT.L.some(i => !CT.sel.has(i) && L.some(j => ctHit(i, j)))) { L.forEach((i, n) => { [i.x, i.y] = was[n]; }); setMsg('No room for them in one row'); } return ctSync(); }
  if (a === 'add') { const [w, h] = CTSIZE[k]; for (let y = 0; y + h <= CTH; y++) for (let x = 0; x + w <= CTW; x++) { const it = { k, c: null, x, y, w, h }; if (!CT.L.some(i => ctHit(i, it))) { CT.L.push(it); CT.sel = new Set([it]); CT.last = null; setMsg(`Touch the real ${CTKIND[k].toLowerCase()}, and this is it`); return ctSync(); } } setMsg('No room: take something away first'); }
}
function ctLay(e, t) { // move, resize, or choose with a drag around
  const b = win.querySelector('.ctb'), s = ctScale(), r = b.getBoundingClientRect(), it = t && CT.L[+t.dataset.cti], sx = e.clientX, sy = e.clientY;
  if (!it) { const x0 = (sx - r.left) / s, y0 = (sy - r.top) / s, keep = e.shiftKey ? [...CT.sel] : []; CT.sel = new Set(keep); CT.last = null; ctSync(); const rub = document.createElement('div'); rub.className = 'ctrub';
    return ctFollow(q => { const x = (q.clientX - r.left) / s, y = (q.clientY - r.top) / s, R = { x: Math.min(x, x0) / CTU, y: Math.min(y, y0) / CTU, w: Math.abs(x - x0) / CTU, h: Math.abs(y - y0) / CTU }; CT.sel = new Set([...keep, ...CT.L.filter(i => ctHit(i, R))]); ctSync(); rub.style.cssText = `left:${R.x * CTU}px;top:${R.y * CTU}px;width:${R.w * CTU}px;height:${R.h * CTU}px`; win.querySelector('.ctb').append(rub); }, () => rub.remove()); }
  if (e.target.closest('.rs')) { const w = it.w, h = it.h, o = { w, h }; return ctFollow(q => { it.w = clamp(w + Math.round((q.clientX - sx) / s / CTU), it.k === 'keys' ? 14 : 3, CTW - it.x); it.h = clamp(h + Math.round((q.clientY - sy) / s / CTU), it.k === 'knob' ? 6 : 3, CTH - it.y); it.bad = CT.L.some(i => i !== it && ctHit(i, it)); if (!it.bad) Object.assign(o, { w: it.w, h: it.h }); ctSync(); }, () => { Object.assign(it, o); it.bad = false; ctSync(); }); }
  if (e.shiftKey) { if (CT.sel.has(it)) CT.sel.delete(it); else CT.sel.add(it); return ctSync(); }
  if (!CT.sel.has(it)) CT.sel = new Set([it]); CT.last = null; ctSync(); const L = [...CT.sel], was = L.map(i => [i.x, i.y]), mx = Math.min(...L.map(i => i.x)), my = Math.min(...L.map(i => i.y)), Mx = Math.max(...L.map(i => i.x + i.w)), My = Math.max(...L.map(i => i.y + i.h));
  const over = () => CT.L.filter(i => !CT.sel.has(i) && L.some(j => ctHit(i, j)));
  ctFollow(q => { const dx = clamp(Math.round((q.clientX - sx) / s / CTU), -mx, CTW - Mx), dy = clamp(Math.round((q.clientY - sy) / s / CTU), -my, CTH - My); L.forEach((i, n) => { i.x = was[n][0] + dx; i.y = was[n][1] + dy; }); const o = over(); L.forEach(i => { i.bad = !!o.length; }); ctSync(); },
    () => { const o = over(); L.forEach(i => { i.bad = false; }); if (o.length) { const near = o.sort((a, c) => Math.abs(a.x - it.x) + Math.abs(a.y - it.y) - Math.abs(c.x - it.x) - Math.abs(c.y - it.y))[0]; // onto another of its size: they change places
      if (L.length === 1 && near.w === it.w && near.h === it.h) { [it.x, it.y] = [near.x, near.y]; [near.x, near.y] = was[0]; setMsg('They changed places'); } else { L.forEach((i, n) => { [i.x, i.y] = was[n]; }); setMsg('There is something there already'); } } ctSync(); });
}
window.addEventListener('pointerdown', e => {
  if (!S.task.ctl || !win.contains(e.target) || e.button || (NL.pop && NL.pop.el.contains(e.target))) return; const q = s => e.target.closest(s), eat = () => { e.stopPropagation(); e.preventDefault(); hideTip(); if (nxOpen) nxClose(); };
  const dk = q('[data-dk]'), y0 = e.clientY, x0 = e.clientX;
  if (dk) { eat(); nlClose(); const c = +dk.dataset.dk; if (c < 100) { const p = ctHw(c), kn = dk.classList.contains('kn'); let moved = false; if (!kn && c === 1) ctReal(c, p + 1e-6); return ctFollow(m => { const d = y0 - m.clientY + (kn ? m.clientX - x0 : 0); if (Math.abs(d) > 2) moved = true; if (moved) ctReal(c, p + d / (kn ? 160 : 70)); }, () => { if (c === 2) { CT.hw[2] = .5; ctSync(); } else if (!moved && (c === 14 || c === 22)) { const n = c === 14 ? 130 : 131; ctStrike(n, true); ctStrike(n, false); } }); }
    const n = c + (dk.classList.contains('pa') ? CT.bank * 8 : 0); ctStrike(n, true); return ctFollow(() => {}, () => ctStrike(n, false)); }
  if (q('[data-ctauto]')) { eat(); return ctAuto(); } if (q('[data-ctbank]')) { eat(); CT.bank = 1 - CT.bank; q('[data-ctbank]').textContent = CT.bank ? 'Pads 9–16' : 'Pads 1–8'; return ctSync(); }
  const fb = q('[data-ctf]'); if (fb) { eat(); nlClose(); return ctDo(fb.dataset.ctf, fb.dataset.v, e); }
  if (CT.lay && q('.ctb')) { eat(); nlClose(); return ctLay(e, q('.ct')); }
  const nm = q('.ct [data-ctn]'); // a name: a click says what it plays, or waits for a setting; a drag onto a setting ties it
  if (nm) { eat(); nlClose(); const c = +nm.dataset.ctn, w = win.getBoundingClientRect(), s = ctScale(), a = nm.getBoundingClientRect(), ax = (a.left + a.width / 2 - w.left) / s, ay = (a.top - w.top) / s; let line = null, at = null;
    return ctFollow(m => { if (!line && Math.hypot(m.clientX - x0, m.clientY - y0) < 5) return; if (!line) { CT.tie = c; CT.run = false; ctSync(); win.insertAdjacentHTML('beforeend', `<svg class="ctline" width="${win.offsetWidth}" height="${win.offsetHeight}"><path/></svg>`); line = win.querySelector('.ctline'); }
      const mx = (m.clientX - w.left) / s, my = (m.clientY - w.top) / s; line.firstElementChild.setAttribute('d', `M${ax} ${ay}C${ax} ${ay - 60} ${mx - 70} ${my} ${mx} ${my}`); const u = document.elementFromPoint(m.clientX, m.clientY), row = u && u.closest('.nxr[data-nlr], .nxbig'); win.querySelectorAll('.cthov').forEach(x => x.classList.remove('cthov')); if (row) row.classList.add('cthov'); at = m; },
    () => { if (line) { line.remove(); const u = at && document.elementFromPoint(at.clientX, at.clientY), o = u && u.closest('.nxr[data-nlr], .nxbig'), id = o && nlAt({ target: u, clientX: at.clientX, clientY: at.clientY }); if (id) return ctBind(c, o.dataset.nlk || o.dataset.key, id); CT.tie = null; setMsg('Let go on a setting to tie it'); return ctSync(); }
      if (ctTies(c).length && CT.tie == null) return ctMenu(c, e); CT.tie = CT.tie === c ? null : c; CT.run = false; if (CT.tie == null) ctStop(); else ctAsk(); }); }
  const tn = q('[data-ctt]'); if (tn) { eat(); nlClose(); const c = +tn.dataset.ctt, it = ctIt(c), T = ctTies(c), p = T.length ? ctPos(T[0]) : ctHw(c); let moved = false;
    return ctFollow(m => { const d = y0 - m.clientY + (it.k === 'knob' ? m.clientX - x0 : 0); if (Math.abs(d) > 2) moved = true; if (!moved) return; const to = clamp(p + d / (m.shiftKey ? 1200 : it.k === 'knob' ? 160 : it.h * CTU - 36), 0, 1);
      if (NL.key) { const was = ctHw(c); CT.hw[c] = to; nlPlay(c, to, was); return ctSync(); } if (!T.length) { CT.hw[c] = to; setMsg(c === 2 ? 'Pitch bend, to the armed track' : `${ctSays(it)} plays nothing yet: press its name to tie it`); return ctSync(); } ctScreen(c, to); ctHot(c); }, () => { if (c === 2) { CT.hw[2] = .5; ctSync(); } if (!moved && it.press) { ctStrike(it.press, true); ctStrike(it.press, false); } }); }
  const st = q('[data-cts]'); if (st) { eat(); nlClose(); const c = +st.dataset.cts; ctStrike(c, true); return ctFollow(() => {}, () => ctStrike(c, false)); }
  if (CT.tie != null) { const w = q('[data-bi]'), id = w && nlAt(e); if (id) { eat(); nlClose(); return ctBind(CT.tie, w.dataset.bi, id); } }
}, true);
window.addEventListener('contextmenu', e => { const c = S.task.ctl && win.contains(e.target) && e.target.closest('.ct'); if (!c) return; e.preventDefault(); e.stopPropagation(); if (CT.lay) return; const it = CT.L[+c.dataset.cti]; if (it.k !== 'keys') { if (ctTies(it.c).length) ctMenu(it.c, e); else { CT.tie = it.c; ctAsk(); } } }, true);
win.addEventListener('pointerover', e => { if (!S.task.ctl || CT.tie != null || e.buttons) return; const t = e.target.closest('.ct'), r = e.target.closest('.nxr[data-nlr], .nxbig'); let c = t && !CT.lay ? CT.L[+t.dataset.cti].c : null;
  if (r) { const f = nxOf(r.dataset.nlk || r.dataset.key), id = nlAt(e), o = f && f.ties && f.ties.find(x => x.id === id || (x.id === 'cuts.b' && /^cuts/.test(id || ''))); c = o ? o.c : null; }
  if (c === CT.hov) return; CT.hov = c; win.querySelectorAll('.ct.hov').forEach(x => x.classList.remove('hov')); if (c != null) CT.L.forEach((i, n) => { if (i.c === c && ctTies(c).length) win.querySelector(`[data-cti="${n}"]`)?.classList.add('hov'); }); ctMark(); });
document.addEventListener('pointerup', () => { if (S.task.ctl && NL.pop) setTimeout(ctSync, 0); });
document.addEventListener('keydown', e => { if (!S.task.ctl || nxOpen || NL.pop || NL.key) return; const eat = () => { e.stopPropagation(); e.preventDefault(); };
  if (CT.tie != null && e.key === 'Escape') { eat(); return ctStop(); } if (!CT.lay) return;
  if (e.key === 'Escape') { eat(); if (CT.keys || CT.sel.size) { CT.keys = 0; CT.sel = new Set(); ctSync(); } else ctDo('lay'); } else if (e.key === 'Enter') { eat(); if (CT.L.length) { CT.row = true; ctSync(); } } else if ((e.key === 'Backspace' || e.key === 'Delete') && CT.sel.size) { eat(); ctDo('rm'); }
  else if (/^Arrow/.test(e.key) && CT.sel.size) { eat(); const [dx, dy] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key], L = [...CT.sel], ok = L.every(i => i.x + dx >= 0 && i.x + dx + i.w <= CTW && i.y + dy >= 0 && i.y + dy + i.h <= CTH) && !CT.L.some(i => !CT.sel.has(i) && L.some(j => ctHit(i, { ...j, x: j.x + dx, y: j.y + dy }))); if (ok) L.forEach(i => { i.x += dx; i.y += dy; }); ctSync(); } }, true);

// ---------- the states ----------
const CTFX = [['Reverb', { size: 62, decay: 3.4, mix: 38 }], ['Delay', { fb: 48, mix: 22 }]];
const CTTIES = { 0: [['size', 14], ['decay', 15], ['damp', 16], ['mix', 17], ['cuts.b', 18], ['big', 136], ['mod', 1]], 1: [['fb', 22], ['mix', 23], ['diff', 24], ['cuts.0', 25], ['cuts.1', 26], ['duck', 137]] };
function ctDemo(msg, o = {}, then) {
  nlDemo(CTFX, msg, o.ties === false ? {} : CTTIES); NL.ctl = false; Object.assign(CT, { L: ctMini(), lay: false, tie: null, run: false, sel: new Set(), hw: {}, dn: new Set(), hot: null, hov: null, away: false, desk: true, bank: 0, row: false, keys: 0, last: null, name: 'MiniLab II', fresh: null }, o.set); CT.auto++;
  if (o.ties !== false) byId(NXTID).fx.forEach(f => f.ties.forEach(t => { const v = nlVal(f, t.id); if (t.c < 100) { CT.hw[t.c] = v.get(); t.caught = true; t.put = v.get(); } }));
  S.task.ctl = { x: 16, y: 76 }; S.plugwins.forEach((p, i) => { p.x = 646 + i * 264; p.y = 76; }); if (then) then(); }
const calmBeforeCtl = resetExtras;
resetExtras = () => { calmBeforeCtl(); S.task.ctl = null; CT.tie = null; CT.run = false; CT.auto++; CT.keys = 0; win.classList.remove('cttie'); win.querySelectorAll('.ctline').forEach(x => x.remove()); }; // eslint-disable-line no-func-assign
CMDS.push({ n: 'MIDI controller', id: 'view.controller', k: '', alias: 'knobs, pads, midi learn, minilab, control surface', f: () => { S.task.ctl = S.task.ctl || { x: 16, y: 76 }; if (!CT.L.length) CT.L = ctMini(); render(); } });
Object.assign(DEMOS, {
  ctlplay: () => ctDemo('Turn a knob, in the window or on the desk. Rest on one to see the setting it plays'),
  ctldraw: () => ctDemo('Touch the knobs of the one on the desk from left to right, or let it be done for you', { ties: false, set: { L: [], lay: true } }),
  ctllay: () => ctDemo('Drag to move, drag around several to choose them; touch the real one to find it here', {}, () => { CT.lay = true; CT.sel = new Set([ctIt(17)]); }),
  ctltie: () => ctDemo('', { ties: false, set: { run: true, tie: 14 } }, () => { S.msg = 'The first knob waits: press a setting of the Reverb or the Delay, then the next knob waits'; }),
  ctlcatch: () => ctDemo('The first knob was turned on the screen: the ring is where the real one stands. Turn that through the value and it catches', {}, () => { const f = byId(NXTID).fx[0], t = nlTie(f, 'size'); CT.hw[14] = .2; Object.assign(t, { caught: false, off: .2 }); f.nx.size = 74; }),
  ctlaway: () => ctDemo('The controller is at home. Its panel plays the same settings with the pointer', { set: { away: true, desk: false } }),
});
