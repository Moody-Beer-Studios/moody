// The mock of the window, 61: several songs open (proposal, #projects). A second song in a window of its own over this one:
// each has its undo, selection and save. One window has the sound (playing, recording, inputs, controllers); the other says which.
// Items copied in one are pasted in the other, their recordings with them.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.pjwin { position: absolute; z-index: 30; width: 700px; height: 348px; display: flex; flex-direction: column; background: var(--bg); border: 1px solid var(--line); border-radius: 10px; overflow: hidden; box-shadow: var(--shadow); }
.pjwin .titlebar { touch-action: none; }
.pjfront > .titlebar { color: var(--text); font-weight: 600; } .pjback > .titlebar .lights i { opacity: .25; }
.pjwin .pjtop { height: 44px; flex: none; display: flex; align-items: center; gap: 4px; padding: 0 12px; background: var(--panel); border-bottom: 1px solid var(--line); }
.pjwin .pjpos { font: 15px var(--f-mono); margin-left: 8px; padding: 4px 10px; border-radius: 6px; background: var(--groove); }
.pjsound { display: inline-flex; align-items: center; gap: 6px; height: 24px; margin-left: 8px; padding: 0 9px !important; border-radius: 5px; background: color-mix(in srgb, var(--accent) 16%, transparent) !important; color: var(--text); white-space: nowrap; font-size: 11.5px; }
.pjsound .ic { color: var(--accent); } .pjsound.rec { background: color-mix(in srgb, var(--armed) 18%, transparent) !important; } .pjsound.rec .ic { color: var(--armed); }
.pjrows { flex: 1; position: relative; overflow: hidden; } .pjrow { display: flex; height: 62px; border-bottom: 1px solid var(--line); }
.pjrow > b { width: 128px; flex: none; padding: 9px 10px; background: var(--panel); border-right: 1px solid var(--line); border-left: 4px solid var(--pjc); font: 600 12px var(--f-ui); }
.pjrow > div { flex: 1; position: relative; }
.pjit { position: absolute; top: 4px; bottom: 4px; border-radius: 3px; border: 1px solid var(--pjc); background: color-mix(in srgb, var(--pjc) 26%, transparent); overflow: hidden; font-size: 10.5px; }
.pjit span { display: block; padding: 1px 5px; background: color-mix(in srgb, var(--pjc) 38%, transparent); white-space: nowrap; font-weight: 600; } .pjit svg { width: 100%; height: 34px; display: block; }
.pjit.sel { box-shadow: 0 0 0 2px var(--text); }
.pjhead { position: absolute; top: 0; bottom: 0; width: 1px; background: var(--text); } .pjhead.rec { background: var(--armed); width: 2px; }
.pjstat { height: 24px; flex: none; display: flex; align-items: center; padding: 0 12px; font-size: 11.5px; color: var(--dim); background: var(--panel); border-top: 1px solid var(--line); }
</style>`);

const PJ0 = () => ({ on: false, x: 556, y: 526, front: 'a', sound: 'a', play: false, rec: false, pos: 3.2, sel: null, clip: null, msg: '', list: null, fresh: false });
const PJ = PJ0(), PJNAME = { a: 'Idea 2026-11-17', b: 'The Great Nothing' };
// the other song: a track's name, colour and items [from, to, name, midi]
const PJSONG = [['Riff guitar', 2, [[1, 4, 'Slow riff'], [5, 8, 'Slow riff 2']]], ['Bass', 1, [[1, 8, 'Bass take 4']]], ['Keys', 5, [[3, 7, 'Organ', true]]]];
const pjBusy = w => w === 'a' ? S.playing || S.recording : PJ.play || PJ.rec;
const pjRecs = w => w === 'a' ? S.recording : PJ.rec;
const pjOther = w => w === 'a' ? 'b' : 'a';
const pjSay = (w, m) => { if (w === 'a') S.msg = m; else PJ.msg = m; };
function pjStop(w) { if (w === 'a') { S.playing = false; } else { PJ.play = false; } }
// going to a window brings the sound along, unless the other one is playing or recording
function pjGo(w) { const was = PJ.front + PJ.sound; PJ.front = w; if (!pjBusy(PJ.sound)) PJ.sound = w; return was !== PJ.front + PJ.sound; }
// playing or recording in a window takes the sound; never from one that records
function pjTake(w) {
  const o = pjOther(w); PJ.front = w;
  if (pjRecs(o)) { pjSay(w, `“${PJNAME[o]}” is recording: stop it there first`); return false; }
  if (pjBusy(o)) { pjStop(o); pjSay(o, `Stopped: “${PJNAME[w]}” plays now`); }
  PJ.sound = w; return true;
}
const pjChip = w => { const o = pjOther(w), r = pjRecs(o); if (!pjBusy(o)) return '';
  return `<button class="pjsound ${r ? 'rec' : ''}" data-act="pjgo" data-v="${o}" ${tip(`The sound, the inputs and the controllers are with “${PJNAME[o]}”: click to go there`)}>${ic(r ? 'record' : 'speaker', 's12')}${esc(PJNAME[o])} ${r ? 'is recording' : 'is playing'}</button>`; };
function pjWave(seed, midi) { const r = rng(seed); if (midi) return `<svg viewBox="0 0 100 34" preserveAspectRatio="none">${Array.from({ length: 12 }, (_, i) => `<rect x="${i * 8 + 2}" y="${(6 + r() * 20).toFixed(1)}" width="6" height="3" fill="var(--pjc)"/>`).join('')}</svg>`;
  return `<svg viewBox="0 0 100 34" preserveAspectRatio="none"><path fill="var(--pjc)" d="${Array.from({ length: 100 }, (_, i) => { const h = 2 + (12 * Math.abs(Math.sin(i / 7 + seed)) + 2) * (.5 + r() / 2); return `M${i} ${(17 - h).toFixed(1)}h1v${(2 * h).toFixed(1)}h-1z`; }).join('')}"/></svg>`; }
function pjHTML() {
  const it = ([a, b, n, m], t, i) => `<div class="pjit ${PJ.sel === `${t}:${i}` ? 'sel' : ''}" data-act="pjitem" data-v="${t}:${i}" style="left:${a * 11}%;width:${(b - a) * 11}%"><span>${n}</span>${pjWave(t * 9 + i * 5 + 3, m)}</div>`;
  return `<div class="titlebar"><span class="lights"><i></i><i></i><i></i></span>${PJ.fresh ? 'Moody' : PJNAME.b}</div>
    <div class="pjtop"><button class="b" data-act="pjstop" ${tip('Stop')}>${ic('stop')}</button><button class="b ${PJ.play ? 'playing' : ''}" data-act="pjplay" ${tip('Play', '␣')}>${ic('play')}</button><button class="b rec ${PJ.rec ? 'on' : ''}" data-act="pjrec" ${tip('Record', 'R')}>${ic('record')}</button><span class="pjpos">${Math.floor(PJ.pos) + 1}. 1. 000</span>${pjChip('b')}</div>
    <div class="pjrows">${PJ.fresh ? '<div class="pjrow" style="--pjc:var(--t2)"><b>Audio 1</b><div></div></div>' : PJSONG.map(([n, c, items], t) => `<div class="pjrow" style="--pjc:var(--t${c})"><b>${n}</b><div>${items.map((x, i) => it(x, t, i)).join('')}</div></div>`).join('')}<div class="pjhead ${PJ.rec ? 'rec' : ''}"></div></div>
    <div class="pjstat">${esc(PJ.msg || (PJ.fresh ? 'A new idea, in a window of its own' : 'Click an item, then ⌘C'))}</div>`;
}
const pjPlaceHead = () => { const h = win.querySelector('.pjhead'); if (h) h.style.left = `calc(128px + (100% - 128px) * ${(PJ.pos * .11).toFixed(4)})`; };
function pjDraw() {
  win.classList.toggle('pjfront', PJ.on && PJ.front === 'a'); win.classList.toggle('pjback', PJ.on && PJ.front === 'b');
  if (PJ.list) pjList(); if (!PJ.on) return;
  const centre = win.querySelectorAll('.topbar .zone')[1]; if (centre) centre.insertAdjacentHTML('beforeend', pjChip('a'));
  const d = document.createElement('div'); d.className = `pjwin ${PJ.front === 'b' ? 'pjfront' : 'pjback'}`; d.style.left = PJ.x + 'px'; d.style.top = PJ.y + 'px'; d.innerHTML = pjHTML(); win.appendChild(d); pjPlaceHead();
}
{ const was = drawOverlays; drawOverlays = () => { was(); pjDraw(); }; } // eslint-disable-line no-func-assign
// the recent songs: Enter here, ⌘Enter beside this one; one that is open is gone to
const PJLIST = [['The Great Nothing', '~/Music/Moody/Reaper'], ['affectionate-shannon', 'an idea'], ['sharp-zarlino', 'an idea']];
function pjList() {
  const d = document.createElement('div'); d.className = 'pal';
  d.innerHTML = `<div class="pq"><b>Open a recent project</b></div><div class="plist">${PJLIST.map(([n, w], i) => `<div class="prow ${i === PJ.list.hi ? 'hi' : ''}" data-act="pjopen" data-v="${i}"><span class="t">${n}</span><span class="via">${i === 0 && PJ.on ? 'open in another window' : w}</span></div>`).join('')}</div><div class="phint">Enter opens it here · ⌘Enter in a new window · one that is open already comes to the front</div>`;
  win.appendChild(d);
}
const pjCopy = () => { if (!PJ.sel) { PJ.msg = 'Select an item to copy'; return render(); } const [t, i] = PJ.sel.split(':'), x = PJSONG[t][2][i]; PJ.clip = { n: x[2], midi: !!x[3], len: x[1] - x[0], seed: 60 + +t * 4 + +i }; PJ.msg = `Copied “${x[2]}”. Click the other window and press ⌘V`; closeFloats(); render(); };
const pjPaste = () => {
  closeFloats(); const c = PJ.clip; if (!c) return setMsg('Copy an item in the other window first');
  const want = c.midi ? 'midi' : 'audio', t = T.find(q => S.sel.has(q.id) && q.kind === want && !q.frozen) || byId(c.midi ? 'bass' : 'vox'), at = Math.round(S.pos);
  desel(); (ITEMS[t.id] = ITEMS[t.id] || []).push(mk(at, at + c.len, c.n, c.seed, { sel: true })); S.sel = new Set([t.id]);
  S.msg = c.midi ? `Pasted “${c.n}” on ${t.name}. One undo step` : `Pasted “${c.n}” on ${t.name}, its recording copied into this song. One undo step`; render();
};
Object.assign(ACT2, {
  pjgo: v => { pjGo(v); render(); },
  pjitem: v => { pjGo('b'); PJ.sel = v; PJ.msg = 'Selected here only: ⌘C copies it'; render(); },
  pjcopy: () => pjCopy(), pjpaste: () => pjPaste(),
  pjplay: () => { if (PJ.play) { PJ.play = PJ.rec = false; } else if (pjTake('b')) { PJ.play = true; PJ.msg = ''; } render(); },
  pjrec: () => { if (PJ.rec) { PJ.play = PJ.rec = false; PJ.msg = 'Recorded a take on Riff guitar'; } else if (pjTake('b')) { PJ.play = PJ.rec = true; PJ.msg = 'Recording 1 track: Riff guitar'; } render(); },
  pjstop: () => { pjGo('b'); PJ.play = PJ.rec = false; render(); },
  pjopen: (v, t, el, e) => { PJ.list = null; if (+v === 0) { const was = PJ.on; PJ.on = true; PJ.fresh = false; pjGo('b'); PJ.msg = was ? 'Open already: here it is' : 'Opened in a window of its own'; } else S.msg = e && e.metaKey ? 'It opens in a window of its own' : 'It opens here; this song is saved first'; render(); },
  pjnew: () => { closeFloats(); PJ.on = true; PJ.fresh = true; pjGo('b'); render(); },
});
CMDS.push({ n: 'New window', id: 'window.new', k: '⇧⌘N', alias: 'second project, another song, open beside', f: () => { S.pal = null; ACT2.pjnew(); } });
// this window's own play and record go by the same rule
{
  const plain = play; play = (...a) => { if (PJ.on && !S.playing && !pjTake('a')) return render(); plain(...a); }; // eslint-disable-line no-func-assign
  const before = act; act = (a, el, e) => { if (a === 'record' && PJ.on && !S.recording && !pjTake('a')) return render(); return before(a, el, e); }; // eslint-disable-line no-func-assign
  const ctx = ctxMenu; ctxMenu = (...a) => { const m = menu; menu = (x, y, items) => { if (PJ.on && ['empty', 'item', 'midi'].includes(a[2])) items.splice(items[0] && items[0].h ? 1 : 0, 0, { n: 'Paste items', k: '⌘V', act: 'pjpaste' }, '-'); m(x, y, items); }; try { return ctx(...a); } finally { menu = m; } }; // eslint-disable-line no-func-assign
}
win.addEventListener('pointerdown', e => {
  if (!PJ.on || e.target.closest('.menu, .pop')) return; const box = e.target.closest('.pjwin');
  if (box && e.target.closest('.titlebar')) { const x = e.clientX - PJ.x, y = e.clientY - PJ.y, move = m => { PJ.x = clamp(m.clientX - x, 0, 580); PJ.y = clamp(m.clientY - y, 0, 640); box.style.left = PJ.x + 'px'; box.style.top = PJ.y + 'px'; }, up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); render(); }; addEventListener('pointermove', move); addEventListener('pointerup', up); }
  if (box) { if (!e.target.closest('[data-act]')) { e.stopPropagation(); if (pjGo('b')) render(); } return; }
  if (e.target.closest('[data-act="pjgo"]')) return;
  if (PJ.front === 'b') { pjGo('a'); render(); if (!e.target.closest('[data-act], [data-tg]')) e.stopPropagation(); } // the first press only brings it to the front
}, true);
win.addEventListener('contextmenu', e => { const box = PJ.on && e.target.closest('.pjwin'); if (!box) return; e.preventDefault(); e.stopImmediatePropagation(); const it = e.target.closest('.pjit'); if (!it) return; PJ.sel = it.dataset.v; pjGo('b'); render(); const r = win.getBoundingClientRect(); menu(e.clientX - r.left, e.clientY - r.top, [{ n: 'Copy items', k: '⌘C', act: 'pjcopy' }]); }, true);
win.addEventListener('keydown', e => {
  if (PJ.list) { if (e.key === 'Escape') { PJ.list = null; render(); } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { PJ.list.hi = clamp(PJ.list.hi + (e.key === 'ArrowDown' ? 1 : -1), 0, 2); render(); } else if (e.key === 'Enter') ACT2.pjopen(PJ.list.hi, 0, 0, e); else return; e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (e.metaKey && e.shiftKey && e.key.toLowerCase() === 'n') { e.preventDefault(); e.stopImmediatePropagation(); return ACT2.pjnew(); }
  if (!PJ.on || S.pal) return; const k = e.key.toLowerCase(), cmd = e.metaKey || e.ctrlKey;
  const mine = cmd && k === 'v' && PJ.front === 'a' && PJ.clip ? pjPaste : PJ.front !== 'b' ? null : cmd && k === 'c' ? pjCopy : e.key === ' ' ? ACT2.pjplay : !cmd && k === 'r' ? ACT2.pjrec : () => {};
  if (mine) { e.preventDefault(); e.stopImmediatePropagation(); mine(); }
}, true);
{ const was = extraTick; extraTick = dt => { was(dt); if (PJ.play) { PJ.pos = (PJ.pos + dt * .5) % 8.5; const p = win.querySelector('.pjpos'); if (p) p.textContent = `${Math.floor(PJ.pos) + 1}. ${Math.floor(PJ.pos % 1 * 4) + 1}. 000`; pjPlaceHead(); } }; } // eslint-disable-line no-func-assign

// ---------- the states ----------
{ const was = resetExtras, items = {}; resetExtras = () => { was(); if (items.saved) { Object.keys(ITEMS).forEach(k => delete ITEMS[k]); Object.assign(ITEMS, items.saved); items.saved = null; } Object.assign(PJ, PJ0()); }; // eslint-disable-line no-func-assign
  PJ0.open = o => { calm(); items.saved = Object.fromEntries(Object.entries(ITEMS).map(([k, v]) => [k, [...v]])); S.lower = false; S.range = null; S.playing = S.recording = false; S.viewStart = 0; S.pos = 27; desel(); S.sel = new Set(['vox']); Object.assign(PJ, { on: true }, o); }; }
Object.assign(DEMOS, {
  projects: () => { PJ0.open({ front: 'b', sound: 'b', sel: '0:0', msg: '⌘C copies the riff; then click the other window and press ⌘V' }); },
  projpaste: () => { PJ0.open({ clip: { n: 'Slow riff', len: 3, seed: 60 } }); pjPaste(); },
  projplay: () => { PJ0.open({ front: 'b', msg: 'Looking around while the other song plays. Play here stops it' }); S.pos = 6; S.playFrom = 6; S.playing = true; },
  projrec: () => { PJ0.open({ front: 'b', msg: '“Idea 2026-11-17” is recording: stop it there first' }); S.pos = 27; S.playFrom = 27; S.playing = S.recording = true; },
  projopen: () => { PJ0.open({ on: false }); PJ.list = { hi: 0 }; S.msg = '⇧⌘O: the songs you had open last'; },
});
