// The mock of the window, 57: a played groove on another part (#groove). Copy groove takes the timing and
// accents of the selected item (or of the notes selected in the Editor); Apply groove… puts them on another part from a
// small window. What the sliders do is seen in the item and the Editor and heard at once; Apply keeps it as one step.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
div:has(> .ob > .gvsheet) .where { display: none; }
.gvsheet { display: grid; gap: 9px; padding: 11px 13px; font-size: 12px; }
.gvsheet .gvfrom { color: var(--dim); } .gvsheet .gvfrom b { color: var(--text); font-weight: 600; }
.gvpic { display: block; width: 100%; height: 118px; background: var(--groove); border-radius: 5px; }
.gvpic text { font: 9.5px var(--f-ui); fill: var(--dim); }
.gvsheet .gvrow { display: grid; grid-template-columns: 64px 1fr 40px; align-items: center; gap: 8px; min-height: 24px; }
.gvsheet .gvrow > span { color: var(--dim); } .gvsheet .gvrow > b { font: 500 12px var(--f-mono); text-align: right; }
.gvsheet .gvrow > div { display: flex; gap: 3px; grid-column: 2 / 4; } .gvsheet .gvrow .sbt { height: 22px; padding: 0 9px; }
.gvsheet .gvrec div { align-items: center; gap: 7px; } .gvsheet .gvrec { cursor: pointer; } .gvsheet .gvrec input { pointer-events: none; margin: 0; accent-color: var(--accent); }
.gvsheet input[type=range] { width: 100%; margin: 0; accent-color: var(--accent); touch-action: none; }
.gvsheet .gvgo { display: flex; gap: 6px; align-items: center; margin-top: 2px; } .gvsheet .gvgo .sbt { height: 25px; padding: 0 12px; } .gvsheet .gvgo i { flex: 1; }
</style>`);

const GV = { on: false, open: null, copied: null, it: null, base: null, rec: false, hits: null };
// a shaker played over two bars: [beat, how late in beats, velocity], a little different each time round
const GV_PLAYED = Array.from({ length: 32 }, (_, i) => { const k = i % 4; return [i * .25, [0, .055, .018, .085][k] + (i % 3) * .004, [92, 46, 74, 58][k] + (i % 8 === 4 ? 26 : 0) + (i % 5) * 2]; });
const gvNote = (s, p, v, d = .12) => ({ s, d, p, v });
const gvFlat = () => { const out = []; for (let b = 0; b < 16; b += 4) { for (let i = 0; i < 16; i++) out.push(gvNote(b + i * .25, 42, 84)); [1, 3].forEach(s => out.push(gvNote(b + s, 38, 100))); [0, 1.75, 2.5].forEach(s => out.push(gvNote(b + s, 36, 104))); } return out; };
const GV_TRACKS = [['gvshaker', 'Shaker', 4], ['gvperc', 'Programmed drums', 5]];
const gvMean = a => a.reduce((x, y) => x + y, 0) / a.length;
// the groove read on a grid of o.step over o.bars: how late and how much harder each line was played
function gvRead(o) {
  const cells = {}, by = {};
  GV_PLAYED.forEach(([s, late, v]) => { const at = s + late, l = Math.round(at / o.step), q = by[l]; if (!q || v > q.v) by[l] = { push: at - l * o.step, v }; });
  const usual = gvMean(Object.values(by).map(q => q.v)), per = o.bars * 4 / o.step;
  Object.entries(by).forEach(([l, q]) => (cells[l % per] = cells[l % per] || []).push(q));
  return l => { const c = cells[l % per]; return c ? { push: gvMean(c.map(q => q.push)), acc: gvMean(c.map(q => q.v)) - usual } : { push: 0, acc: 0 }; };
}
function gvPut() {
  const o = GV.open; if (!o || !GV.it) return; const at = gvRead(o), t = o.was ? 0 : o.timing / 100, a = o.was ? 0 : o.accents / 100;
  const loud = GV.rec && !o.audio ? 0 : a, now = GV.base.map(n => { const l = Math.round(n.s / o.step), on = Math.abs(n.s - l * o.step) < 1e-6;
    if (on) { const g = at(l); return { ...n, s: Math.max(0, n.s + t * g.push), v: Math.round(clamp(n.v + loud * g.acc, 1, 127)) }; }
    return { ...n, s: n.s + t * (at(Math.floor(n.s / o.step)).push + at(Math.ceil(n.s / o.step)).push) / 2 }; });
  if (GV.rec) GV.hits = now; else GV.it.notes = now;
}
// above, what was played; below, the part as it is now, both against the lines of the grid
function gvPicture() {
  const o = GV.open, W = 334, beats = o.bars * 4, x = b => 6 + b / beats * (W - 12), P = [];
  for (let l = 0; l <= beats / o.step; l++) { const b = l * o.step, h = b % 4 === 0 ? 1 : b % 1 === 0 ? .55 : .25; P.push(`<path d="M${x(b).toFixed(1)} 16V60M${x(b).toFixed(1)} 80V114" stroke="var(--dim)" stroke-width=".7" opacity="${h}"/>`); }
  const bar = (b, v, foot, c) => { const h = v / 127 * 34; return `<rect x="${x(b).toFixed(1)}" y="${(foot - h).toFixed(1)}" width="${beats > 4 ? 2.6 : 4}" height="${h.toFixed(1)}" rx="1" fill="${c}"/>`; };
  GV_PLAYED.forEach(([s, late, v]) => { if (s < beats) P.push(bar(s + late, v, 60, 'var(--t4)')); });
  ((GV.rec ? GV.hits : GV.it.notes) || []).filter(n => n.p === 42 && n.s < beats - .01).forEach(n => P.push(bar(n.s, n.v, 114, 'var(--t5)')));
  return `<svg class="gvpic" viewBox="0 0 ${W} 118" preserveAspectRatio="none" aria-label="The groove above, the part below"><line x1="0" x2="${W}" y1="64" y2="64" stroke="var(--line)"/>${P.join('')}<text x="6" y="10">Shaker, as played</text><text x="6" y="75">${GV.rec ? 'Drum loop' : 'The hats'}, ${o.was ? 'as they were' : 'with the groove'}</text></svg>`;
}
const gvSheet = () => { const o = GV.open; const slide = (k, n, why) => `<div class="gvrow"><span>${n}</span><input type="range" min="0" max="100" value="${o[k]}" data-gv="${k}" aria-label="${n}" ${tip(why)}><b>${o[k]}%</b></div>`;
  const pick = (k, n, opts) => `<div class="gvrow"><span>${n}</span><div>${opts.map(([v, t]) => sbt(t, o[k] === v, 'gvset', `${k}:${v}`)).join('')}</div></div>`;
  return `<div class="gvsheet"><div class="gvfrom">From <b>Shaker</b> to <b>${GV.rec ? 'Drum loop' : 'Programmed drums'}</b></div><div class="gvp">${gvPicture()}</div>
    ${slide('timing', 'Timing', 'How far each note goes to where the groove played it')}${slide('accents', 'Accents', 'How much louder and softer notes follow the groove')}
    ${GV.rec ? `<div class="gvrow gvrec" data-act="gvaudio" ${tip('Each hit louder or softer through the item’s gain line, which you can still draw in')}><span></span><div><input type="checkbox" tabindex="-1" ${o.audio ? 'checked' : ''}> Accents on the recording too</div></div>` : ''}
    ${pick('bars', 'Repeats', [[1, 'Every bar'], [2, 'Every 2 bars']])}${pick('step', 'Grid', [[.5, '1/8'], [.25, '1/16']])}
    <div class="gvgo">${sbt('Hear it as it was', o.was, 'gvwas', '', tip('Switch between before and after while it plays'))}<i></i>${sbt('Cancel', false, 'gvclose')}${sbt('Apply', true, 'gvapply')}</div></div>`; };
const gvClose = keep => { if (!keep && GV.it && !GV.rec) GV.it.notes = GV.base; GV.open = null; };
const gvSel = () => Object.keys(ITEMS).find(k => ITEMS[k].some(i => i.sel));
Object.assign(ACT2, {
  gvcopy: () => { closeFloats(); GV.copied = true; S.msg = 'Copied the groove of “Shaker loop”: 2 bars, sixteenths. Select a part and choose Apply groove…'; render(); },
  gvopen: () => { closeFloats(); if (!GV.copied) return setMsg('Copy the groove of a played part first'); if (gvSel() !== 'gvperc') return setMsg('Select the part to put the groove on');
    GV.it = ITEMS.gvperc.find(i => i.sel); GV.base = GV.rec ? gvFlat().filter(n => n.p === 42).map(n => ({ ...n, v: n.s % 1 ? 70 : 100 })) : notesOf('gvperc', GV.it); GV.open = { x: 812, y: 76, timing: 100, accents: 100, bars: 2, step: .25, was: false, audio: false }; gvPut(); render(); },
  gvaudio: () => { GV.open.audio = !GV.open.audio; GV.open.was = false; gvPut(); render(); },
  gvset: v => { const [k, n] = v.split(':'); GV.open[k] = +n; gvPut(); render(); },
  gvwas: () => { GV.open.was = !GV.open.was; gvPut(); render(); },
  gvclose: () => { gvClose(false); S.msg = 'Nothing changed'; render(); },
  gvapply: () => { const o = GV.open; o.was = false; gvPut(); gvClose(true); S.msg = `Groove of “Shaker loop” on “${GV.rec ? 'Drum loop' : 'Programmed beat'}”: timing ${o.timing}%, accents ${o.accents}%. One undo step`; render(); },
});
win.addEventListener('input', e => { const k = e.target.dataset && e.target.dataset.gv; if (!k || !GV.open) return; GV.open[k] = +e.target.value; GV.open.was = false; gvPut();
  e.target.parentElement.querySelector('b').textContent = `${e.target.value}%`; win.querySelector('.gvp').innerHTML = gvPicture(); win.querySelector('.gvsheet [data-act="gvwas"]').classList.remove('on'); drawLanes(); drawEditor(); });
{
  const closeWas = ACT2.owclose; ACT2.owclose = v => { if (v === 'groove') return ACT2.gvclose(); closeWas(v); };
  const drawWas = drawWindows; drawWindows = () => { drawWas(); if (GV.open) owin('groove', 'Apply groove', GV.open, 360, GV.rec ? 389 : 356, gvSheet(), 'task'); }; // eslint-disable-line no-func-assign
}
const ctxMenuBeforeGroove = ctxMenu;
ctxMenu = (...a) => { // eslint-disable-line no-func-assign
  const plain = menu; menu = (x, y, items) => { const d = items.findIndex(i => /^Mute or unmute items/.test(i.n || '')); // eslint-disable-line no-func-assign
    if (GV.on && d >= 0) items.splice(d, 0, { n: 'Copy groove', act: 'gvcopy' }, { n: 'Apply groove…', act: 'gvopen' }, '-'); plain(x, y, items); };
  try { return ctxMenuBeforeGroove(...a); } finally { menu = plain; } // eslint-disable-line no-func-assign
};

// ---------- the states ----------
const resetExtrasGroove = resetExtras;
resetExtras = () => { resetExtrasGroove(); Object.assign(GV, { on: false, open: null, copied: null, it: null, base: null, rec: false, hits: null }); GV_TRACKS.forEach(([id]) => { const i = T.findIndex(t => t.id === id); if (i >= 0) T.splice(i, 1); delete ITEMS[id]; }); }; // eslint-disable-line no-func-assign
function gvSong(sel, rec) {
  calm(); GV.on = true; GV.rec = !!rec; S.playing = false; S.recording = false; S.viewStart = 0; S.range = null; desel();
  GV_TRACKS.forEach(([id, name, c], k) => { levels[id] = levels[id] || { l: 0, r: 0, tl: 0 }; T.splice(k, 0, { id, name, c, kind: 'midi', drum: true, input: 'MIDI', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' }); });
  ITEMS.gvshaker = [mk(2, 4, 'Shaker loop', 4, { notes: GV_PLAYED.map(([s, late, v]) => gvNote(s + late, 42, Math.round(v))) })];
  ITEMS.gvperc = [mk(6, 10, 'Programmed beat', 5, { notes: gvFlat() })];
  if (rec) { Object.assign(byId('gvperc'), { name: 'Drum loop', kind: 'audio', input: 'In 1', drum: false }); ITEMS.gvperc = [mk(6, 10, 'Drum loop', 7)]; }
  ITEMS[sel][0].sel = true; S.sel = new Set([sel]); S.lower = !rec; S.panel = 'editor'; S.ed.tid = sel; S.ed.i = 0; S.edWhy = null; S.focus = 'editor'; S.pos = ITEMS[sel][0].a;
}
function gvMenu(tid) { setTimeout(() => { const c = win.querySelector('#lanes'), row = (S._rows || []).find(q => q.kind === 'track' && q.t.id === tid); if (!c || !row) return; const r = c.getBoundingClientRect(), k = r.width / c.offsetWidth || 1;
  c.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + (ITEMS[tid][0].a + .9 - S.viewStart) * PXB * k, clientY: r.top + (row.y + 28) * k })); }, 0); }
const gvOpen = (o, rec) => { gvSong('gvperc', rec); GV.copied = true; ACT2.gvopen(); Object.assign(GV.open, o); gvPut(); };
Object.assign(DEMOS, {
  groovecopy: () => { gvSong('gvshaker'); gvMenu('gvshaker'); S.msg = 'A shaker played by hand: a little late, and not every stroke as hard'; },
  groove: () => { gvOpen({}); S.msg = 'Drag Timing and Accents: the notes follow while it plays'; },
  groovetiming: () => { gvOpen({ timing: 60, accents: 0 }); S.msg = 'Some of the timing, and the loudness as it was'; },
  grooveaudio: () => { gvOpen({}, true); S.msg = 'A recording takes the timing; its loudness only when you ask for it'; },
  groovewas: () => { gvOpen({ was: true }); S.msg = 'As it was: every hit on the grid and as loud as the last'; },
});
