// The mock of the window, 46: voice commands (#voice). A fixed list of words Moody hears while your hands are on the
// guitar. The sign beside record is the switch; a strip at the foot of the lanes has the words that count now, few while
// recording, and the one just heard, large. Here a word is said by clicking it. #agent (47) takes what starts with "Moody".
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.win .voicesign { position: relative; } .win .voicesign.on { color: var(--accent); }
.voicesign u { position: absolute; left: 6px; right: 6px; bottom: 3px; height: 2px; border-radius: 1px; background: color-mix(in srgb, var(--accent) 28%, transparent); overflow: hidden; } .voicesign u i { display: block; height: 100%; width: 0; background: var(--accent); }
.vstrip { position: absolute; z-index: 21; left: 264px; bottom: 40px; display: flex; align-items: center; gap: 6px; height: 46px; box-sizing: border-box; padding: 0 8px 0 14px; border-radius: 12px; background: var(--panel); border: 1px solid var(--line); box-shadow: var(--shadow); font: 13px var(--f-ui); color: var(--dim); white-space: nowrap; }
.vstrip > .ic { color: var(--accent); margin-right: 4px; flex: none; } .vstrip.rec { border-color: var(--armed); } .vstrip.rec > .ic { color: var(--armed); }
.win .vstrip .w { height: 30px; padding: 0 11px; border-radius: 8px; background: var(--btn); color: var(--text); font: 600 15px var(--f-ui); } .win .vstrip .w:hover { background: var(--btnh); }
.vstrip.said { height: 66px; padding: 0 20px 0 16px; gap: 12px; } .vstrip .big { font: 600 26px/1 var(--f-ui); color: var(--text); } .vstrip .did { font-size: 15px; color: var(--dim); }
.vstrip.unsure .big { color: var(--dim); } .win .vstrip .all { color: var(--dim); font-size: 12px; padding: 0 8px; height: 30px; } .win .vstrip .all:hover { color: var(--text); }
.vtab { width: 100%; border-collapse: collapse; font-size: 12px; } .vtab td { padding: 5px 10px 5px 0; border-top: 1px solid var(--line); vertical-align: top; } .vtab td:first-child { font-weight: 600; white-space: nowrap; width: 190px; } .vtab td:nth-child(2) { color: var(--dim); } .vtab td:last-child { text-align: right; color: var(--armed); font-size: 11px; white-space: nowrap; padding-right: 0; }
</style>`);

const VO = { on: false, dropped: null, heard: null, start: null, t: 0, timers: [] };
const voAt = (ms, f) => VO.timers.push(setTimeout(f, ms));
// what can be said, what it does, and whether it counts while recording
const VOWORDS = [
  ['stop', 'Stops. The take stays, and the word is not in it', 1],
  ['again', 'Drops this try and records again from the same place. “Redo” does the same', 1],
  ['another take', 'Keeps this one and records the next over it, on a lane of its own', 1],
  ['pause', 'Stops here and stays here. The take stays', 1],
  ['record', 'Records from the playhead, pre-roll first', 0],
  ['play', 'Plays the take you just made, else from the playhead', 0],
  ['next track', 'Arms the track below in place of this one. Also “previous track”', 0],
  ['from 9 to 17', 'Sets the range to record into, by bar numbers. “No range” clears it', 0],
  ['go back', 'To where the last take began', 0],
  ['take it back', 'Undo. While recording, brings back the try that “again” just dropped', 2],
];
const voStart = () => VO.start ?? (S.retry && S.retry.from) ?? S.pos;
const voArmed = () => T.filter(t => t.arm && t.kind === 'audio');
const voBar = b => Math.floor(b) + 1;
function voRoll(from) { VO.start = from; S.retry.from = from; S.pos = from; S.playFrom = from; S.recFrom = from; S.recTo = from; S.recording = S.playing = S._rec = true; S.range = S.range && { ...S.range, on: false }; }
function voKeep() { // the recording lands now, not at the next tick
  S.retry.from = S.retry.from ?? S.recFrom; VO.start = S.retry.from; S.recording = S.playing = S._rec = false; const long = S.recFrom != null && S.recTo - S.recFrom >= .5; finishRecording(); VO.dropped = null; return long;
}
const voTake = () => { const t = voArmed()[0]; return t && LANES[t.id] ? LANES[t.id].length : 1; };
const VODO = {
  'stop': () => { if (!S.recording) { S.playing = false; return 'Stopped'; } const k = voKeep(), a = VO.start; S.pos = a; return k ? `Take ${voTake()} kept` : 'Too short to keep'; },
  'pause': () => { if (!S.recording) { S.playing = false; return `Stopped at bar ${voBar(S.pos)}`; } const at = S.recTo, k = voKeep(); S.pos = at; return k ? `Take ${voTake()} kept, still at bar ${voBar(at)}` : `Still at bar ${voBar(at)}`; },
  'again': () => { const a = voStart(); if (S.recording) { VO.dropped = [a, S.recTo]; S.recFrom = null; S._rec = false; S.recording = false; S.retry.n++; voRoll(a); return `Dropped. Try ${S.retry.n}, from bar ${voBar(a)}`; }
    if (S.retry.after) { retryNow(); voRoll(a); return `Dropped. Try ${S.retry.n}, from bar ${voBar(a)}`; } voRoll(a); return `Recording from bar ${voBar(a)}`; },
  'another take': () => { const a = voStart(); if (S.recording) voKeep(); S.retry.n = 1; S.retry.after = null; voRoll(a); return `Take ${voTake() + (LANES[(voArmed()[0] || {}).id] ? 1 : 0)}, from bar ${voBar(a)}`; },
  'record': () => { if (S.recording) return ''; const r = S.range && S.range.on ? S.range.a : S.pos; S.retry.n = 1; S.retry.after = null; voRoll(r); return `Recording from bar ${voBar(r)}`; },
  'play': () => { const a = VO.start ?? S.pos; S.pos = a; S.playFrom = a; S.playing = true; last = performance.now(); return `Playing from bar ${voBar(a)}`; },
  'next track': () => voMove(1), 'previous track': () => voMove(-1),
  'from 9 to 17': () => { S.range = { a: 8, b: 16, on: true }; S.pos = 8; VO.start = 8; return 'Bars 9 to 17. Say “record”'; },
  'no range': () => { S.range = { ...S.range, on: false }; return 'No range'; },
  'go back': () => { S.pos = VO.start ?? 0; return `At bar ${voBar(S.pos)}`; },
  'take it back': () => { if (S.recording) { const [a, b] = VO.dropped; VO.dropped = null; S.recFrom = a; S.recTo = b; S.retry.from = a; voKeep(); S.pos = a; return `Take ${voTake()} is the try you dropped`; }
    if (!S.retry.after) return 'Nothing to take back'; const n = voTake(), a = VO.start; retryNow(); S.recording = S.playing = S._rec = false; S.recFrom = null; S.pos = a; return `Take ${n} taken back`; },
};
function voMove(d) { const L = T.filter(t => t.kind === 'audio' && t.input), A = voArmed().filter(t => L.includes(t)), i = L.indexOf(d > 0 ? A[A.length - 1] : A[0]), n = L[clamp(i + d, 0, L.length - 1)]; T.forEach(t => { if (t.kind === 'audio') t.arm = t === n; }); S.sel = new Set([n.id]); return `${n.name} is armed`; }

function voSay(word, sure = true) {
  if (!VO.on) return; const row = VOWORDS.find(r => r[0] === word), was = S.recording;
  if (!sure) { VO.heard = { word, did: 'Say it again?', unsure: true }; return voShow(2600); }
  if (was && row && !voCounts(row)) { VO.heard = { word, did: 'Not while recording' }; return voShow(1600); }
  const did = (VODO[word] || (() => ''))(); S.msg = `“${word}”: ${did}`; VO.heard = { word, did }; voShow(was || S.recording ? 2200 : 3200);
}
function voShow(ms) { const h = VO.heard; render(); voAt(ms, () => { if (VO.heard === h) { VO.heard = null; voDraw(); } }); }
const voCounts = r => r[2] === 1 || (r[2] === 2 && VO.dropped); // take it back: only when there is a dropped try
function voNow() { return S.recording ? VOWORDS.filter(voCounts).map(r => r[0]) : S.playing ? ['stop', 'again', 'another take', 'next track'] : S.retry && S.retry.after ? ['play', 'again', 'another take', 'take it back', 'next track'] : ['record', 'play', 'from 9 to 17', 'next track']; }
function voDraw() {
  let el = win.querySelector('.vstrip'); const cap = typeof AG !== 'undefined' && AG.cap; // the conversation's line stands in the same place
  if (!VO.on || cap || S.settings) { if (el) el.remove(); return; }
  if (!el) { el = document.createElement('div'); win.appendChild(el); }
  const h = VO.heard; el.className = `vstrip ${S.recording ? 'rec' : ''} ${h ? 'said' : ''} ${h && h.unsure ? 'unsure' : ''}`; el.dataset.zone = 'voice';
  el.innerHTML = h ? `${ic('mic')}<span class="big">${esc(h.word)}${h.unsure ? '?' : ''}</span><span class="did">${esc(h.did)}</span>`
    : `${ic('mic')}${voNow().map(w => `<button class="w" data-act="vosay" data-v="${w}">${w}</button>`).join('')}<button class="all" data-act="voall" ${tip('Every word, and which microphone listens')}>All words</button>`;
}
{
  const topWas = topPiece;
  topPiece = id => { const h = topWas(id); const on = VO.on || (typeof AG !== 'undefined' && AG.live); // the same sign while the conversation listens
    return id === 'transport' ? h.replace(/<\/div>\s*$/, `<button class="b voicesign ${on ? 'on' : ''}" data-piece="voice" data-act="voice" ${tip(on ? 'Listening for your voice commands — click to stop listening' : 'Voice commands: record, stop and go again without your hands', '⇧⌘V', 'voice.toggle')}>${ic('mic')}${on ? '<u><i></i></u>' : ''}</button></div>`) : h; };
  const renderWas = render; render = () => { renderWas(); voDraw(); };
  const tickWas = extraTick;
  extraTick = dt => { tickWas(dt); if (!VO.on) return; VO.t += dt; if (S.recording && VO.start == null) VO.start = S.recFrom; const i = win.querySelector('.voicesign u i'); if (i) i.style.width = `${VO.heard ? 60 + 35 * Math.abs(Math.sin(VO.t * 9)) : S.playing ? 12 + 8 * Math.abs(Math.sin(VO.t * 6)) : 4}%`; const el = win.querySelector('.vstrip'); if (el && S.recording !== el.classList.contains('rec')) voDraw(); };
  const resetWas = resetExtras; resetExtras = () => { resetWas(); VO.timers.forEach(clearTimeout); if (VO.snap) { const [I, L, C, A] = VO.snap; ['gl', 'gr', 'vox'].forEach(k => { [[ITEMS, I], [LANES, L], [COMP, C]].forEach(([to, from]) => { if (from[k]) to[k] = from[k]; else delete to[k]; }); S.lanesOpen.delete(k); }); T.forEach((t, i) => { t.arm = A[i]; }); } Object.assign(VO, { on: false, dropped: null, heard: null, start: null, timers: [], snap: null }); };
}
Object.assign(ACT2, {
  voice: () => { VO.on = !VO.on; VO.heard = null; S.msg = VO.on ? 'Listening for your voice commands on MacBook Pro Microphone' : 'No longer listening'; render(); },
  vosay: v => voSay(v), voall: () => { S.settings = 'Voice'; render(); },
});
win.addEventListener('keydown', e => { if (e.metaKey && e.shiftKey && e.key.toLowerCase() === 'v') { e.preventDefault(); e.stopImmediatePropagation(); ACT2.voice(); } }, true);

// Settings gains Voice, after Recording
{
  const V = ['Yours, on this computer. What the microphone hears is not kept and not sent', [
    ['Microphone', 'Listens beside the interface you record from, so the guitar’s input stays the guitar’s', 'MacBook Pro Microphone'],
    ['Listen', 'The sign beside record turns it off at any time', ['While a track is armed', 'Always'], 0],
    ['Say “Moody” first', 'When you sing into the microphone that listens, a sung “stop” should not stop you', ['When I sing', 'Always', 'Never'], 0],
    ['A tone when heard', 'Soft, in your headphones. Never in the recording', ['On', 'Off'], 0],
  ]];
  const rest = Object.entries(PLACES); Object.keys(PLACES).forEach(k => delete PLACES[k]); rest.forEach(([k, v]) => { PLACES[k] = v; if (k === 'Recording') PLACES.Voice = V; });
  const setWas = drawSettings;
  drawSettings = () => { setWas(); if (S.settings !== 'Voice') return; win.querySelector('.setw .main').insertAdjacentHTML('beforeend', `<div class="sgrp">What you can say</div><table class="vtab">${VOWORDS.map(([w, d, r]) => `<tr><td>${esc(w)}</td><td>${esc(d)}</td><td>${r === 1 ? 'while recording too' : r ? 'after “again”' : ''}</td></tr>`).join('')}</table>`); };
}

// ---------- its states ----------
const voCalm = () => { calm(); S.recording = S.playing = S._rec = false; S.recFrom = null; S.lower = false; S.loop = false; S.range = { a: 18, b: 26, on: false }; S.viewStart = 0; S.pos = 8; VO.on = true; VO.start = 8;
  VO.snap = [{ ...ITEMS }, Object.fromEntries(Object.entries(LANES).map(([k, v]) => [k, v.slice()])), Object.fromEntries(Object.entries(COMP).map(([k, v]) => [k, v.map(q => q.slice())])), T.map(t => t.arm)]; };
const voRec = to => { S.retry = { from: 8, n: 1, after: null }; voRoll(8); S.pos = S.recTo = to; S.msg = ''; };
Object.assign(DEMOS, {
  voice: () => { voCalm(); S.msg = 'Hands free: nothing here is clicked';
    [[900, 'record'], [4600, 'again'], [9800, 'another take'], [15000, 'stop'], [18600, 'play'], [22500, 'stop'], [25500, 'next track']].forEach(([ms, w]) => voAt(ms, () => voSay(w))); },
  voicerec: () => { voCalm(); voRec(11.2); },
  voicestop: () => { voCalm(); voRec(13); voAt(60, () => { VO.heard = null; VODO.stop(); S.msg = '“stop”: the take is kept, and ends before the word'; render(); }); },
  voicerange: () => { voCalm(); S.pos = 0; VO.start = null; voAt(700, () => voSay('from 9 to 17')); voAt(4300, () => voSay('record')); },
  voiceunsure: () => { voCalm(); voRec(10.4); voAt(500, () => voSay('again', false)); },
  voiceset: () => { voCalm(); S.settings = 'Voice'; },
});
