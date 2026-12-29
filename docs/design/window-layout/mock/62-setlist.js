// The mock of the window, 62: a show from a setlist (proposal, #setlist). The Setlist window: songs that stay projects of
// their own, in the order of the show, what happens after each, and whether each is prepared. Then the stage: the section,
// the bars left in it, what comes next and the next song, read from a few metres away and led by one pedal.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.slw { position: absolute; z-index: 44; left: 330px; top: 116px; width: 620px; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; overflow: hidden; box-shadow: var(--shadow); font-size: 12.5px; }
.slw .slb { padding: 12px 14px 4px; } .slw .sf { display: flex; align-items: center; gap: 10px; padding: 10px 14px 12px; border-top: 1px solid var(--line); }
.slrow { display: grid; grid-template-columns: 18px 24px 1fr auto; align-items: center; gap: 8px; min-height: 48px; padding: 0 10px 0 6px; border-radius: 6px; background: var(--lane); box-shadow: inset 0 0 0 1px var(--line); touch-action: none; }
.slrow.drag { opacity: .5; } .slrow .gr { color: var(--faint); cursor: grab; } .slrow .no { font: 600 15px var(--f-mono); color: var(--dim); text-align: center; }
.slrow b { font: 600 13.5px var(--f-ui); display: block; margin-bottom: 4px; } .slrow small { color: var(--dim); font-size: 11.5px; } .slrow small em { font-style: normal; color: var(--text); }
.slrow .st { display: flex; align-items: center; gap: 6px; color: var(--dim); font-size: 11.5px; } .slrow .st .ic { color: var(--accent); } .slrow .st.bad, .slrow .st.bad .ic { color: var(--armed); } .slrow .st.old .ic { color: var(--dim); }
.slrow .pr { width: 84px; height: 4px; border-radius: 2px; background: var(--groove); overflow: hidden; } .slrow .pr i { display: block; height: 100%; background: var(--accent); }
.win .slthen { all: unset; display: flex; align-items: center; gap: 7px; height: 28px; margin-left: 40px; padding: 0 8px; color: var(--dim); font-size: 11.5px; cursor: pointer; border-radius: 5px; } .win .slthen:hover { color: var(--text); background: var(--hfaint); }
.slthen::before { content: ''; width: 1px; height: 16px; background: var(--hedge); }
.win .slbtn { all: unset; box-sizing: border-box; height: 26px; line-height: 26px; padding: 0 11px; border-radius: 6px; background: var(--btn); color: var(--text); cursor: pointer; white-space: nowrap; font-size: 12px; } .win .slbtn:hover { background: var(--btnh); } .win .slbtn.go { background: var(--accent); color: var(--bg); font-weight: 600; } .win .slbtn.off { opacity: .4; }
.slwhy { margin: 8px 0 6px; padding: 8px 10px; border-radius: 6px; background: color-mix(in srgb, var(--armed) 7%, var(--panel)); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--armed) 45%, var(--line)); line-height: 1.4; display: flex; gap: 8px; align-items: center; } .slwhy > span { flex: 1; }

.sg { position: absolute; inset: 0; z-index: 70; background: #07080a; color: #f6f7fa; font-family: var(--f-ui); display: grid; grid-template-rows: 64px 1fr 96px 92px; cursor: default; touch-action: manipulation; }
.sg .top { display: flex; align-items: center; gap: 18px; padding: 0 32px; font-size: 24px; color: #a9b0bd; } .sg .top b { color: #f6f7fa; font-weight: 600; } .sg .top .sp { flex: 1; } .sg .top .m { font-family: var(--f-mono); font-size: 22px; }
.win .sg button { all: unset; cursor: pointer; padding: 6px 14px; border-radius: 8px; font-size: 18px; color: #a9b0bd; box-shadow: inset 0 0 0 1px #3a404b; } .win .sg button.sure { background: #ff6677; color: #19141b; font-weight: 600; box-shadow: none; }
.sg .mid { display: grid; grid-template-columns: 1.55fr 1fr; min-height: 0; }
.sg .now { padding: 8px 0 0 32px; min-width: 0; } .sg .now h1 { margin: 0; font: 700 124px/1.05 var(--f-ui); letter-spacing: -.03em; white-space: nowrap; }
.sg .left { display: flex; align-items: baseline; gap: 22px; margin-top: -6px; } .sg .left strong { font: 700 380px/.95 var(--f-ui); letter-spacing: -.05em; color: #f4b63f; font-variant-numeric: tabular-nums; } .sg .left span { font-size: 44px; color: #a9b0bd; }
.sg .beats { display: flex; gap: 12px; margin-top: 10px; } .sg .beats i { width: 58px; height: 14px; border-radius: 4px; background: #23272f; } .sg .beats i.on { background: #f6f7fa; } .sg .beats i.on:first-child { background: #f4b63f; }
.sg .then { margin: 16px 32px 24px 0; padding: 26px 30px; border-radius: 16px; background: #14171c; display: flex; flex-direction: column; } .sg .then small { font-size: 26px; color: #a9b0bd; } .sg .then h2 { margin: 6px 0 10px; font: 700 76px/1.05 var(--f-ui); letter-spacing: -.02em; overflow-wrap: anywhere; } .sg .then p { margin: 0; font-size: 32px; color: #a9b0bd; line-height: 1.35; } .sg .then p em { font-style: normal; color: #f4b63f; }
.sg .then.now1 { background: #f4b63f; color: #19141b; } .sg .then.now1 small, .sg .then.now1 p, .sg .then.now1 p em { color: #19141b; }
.sg .form { position: relative; display: flex; gap: 4px; padding: 0 32px 18px; } .sg .form div { position: relative; border-radius: 6px; background: #23272f; overflow: hidden; display: flex; align-items: center; padding-left: 10px; font-size: 20px; color: #a9b0bd; white-space: nowrap; } .sg .form div.on { color: #f6f7fa; box-shadow: inset 0 0 0 2px #f4b63f; } .sg .form i { position: absolute; left: 0; top: 0; bottom: 0; background: #f4b63f38; } .sg .form span { position: relative; }
.sg .next { display: flex; align-items: center; gap: 18px; padding: 0 32px; background: #14171c; font-size: 28px; color: #a9b0bd; } .sg .next b { color: #f6f7fa; font-weight: 600; } .sg .next .sp { flex: 1; }
.sg .wait { grid-row: 2 / 4; padding: 40px 32px 0; } .sg .wait small { font-size: 32px; color: #a9b0bd; } .sg .wait h1 { margin: 8px 0 20px; font: 700 168px/1.02 var(--f-ui); letter-spacing: -.035em; overflow-wrap: anywhere; } .sg .wait p { margin: 0 0 12px; font-size: 44px; color: #a9b0bd; } .sg .wait p b { color: #f6f7fa; font-weight: 600; } .sg .wait p.go { color: #f4b63f; margin-top: 44px; font-weight: 600; }
</style>`);

// a song: its project, the arrangement played, tempo, a note for the stage, its sections [name, bars, beats in a bar]
const SLSONGS = {
  great: { n: 'The Great Nothing', arr: 'Live', bpm: 127, key: 'E minor', note: 'Drop D', parts: [['Intro', 4], ['Riff 1', 8], ['Verse', 8], ['Riffage', 6, 7], ['Chorus', 8], ['Outro', 4]] },
  harbour: { n: 'Cold Harbour', arr: 'As it lies', bpm: 92, key: 'G major', note: 'Capo 2', parts: [['Intro', 4], ['Verse 1', 8], ['Chorus', 8], ['Verse 2', 8], ['Chorus', 8], ['Ending', 2]] },
  boats: { n: 'Paper Boats', arr: 'Short', bpm: 140, key: 'A minor', note: '', parts: [['Verse', 8], ['Chorus', 8], ['Solo', 12], ['Chorus', 8]] },
};
const SLTHEN = [['wait', 'Waits for you'], ['on', 'Straight on'], ['10', 'Goes on after 10 seconds']];
const SL0 = () => ({ open: false, list: [['great', 'ready', 'wait'], ['harbour', 'ready', 'wait']], count: 1, p: 0, why: '', drag: null,
  stage: false, at: 0, state: 'wait', bar: 0, left: 0, gap: 0, sure: 0, over: false, seen: '' });
const SL = SL0();
const slSong = i => SL.list[i] && SLSONGS[SL.list[i][0]];
const slBeats = p => p[2] || 4, slSecs = s => s.parts.reduce((t, p) => t + p[1] * slBeats(p) / (p[2] === 7 ? 2 : 1), 0) * 60 / s.bpm;
const slTime = t => `${Math.floor(t / 60)}:${String(Math.round(t) % 60).padStart(2, '0')}`;
const slPlayable = i => ['ready', 'old', 'gone'].includes(SL.list[i][1]); // a prepared copy is there, whatever became of the project

function slList() {
  const sign = (st, i) => ({ ready: `<div class="st">${ic('sel', 's12')}Ready</div>`,
    old: `<div class="st old" ${tip('The song was changed after it was prepared. The show plays it as it was until you prepare it again')}>${ic('undo', 's12')}Changed since</div>`,
    new: '<div class="st old">Not prepared</div>', busy: `<div class="st"><span>Preparing</span><div class="pr"><i style="width:${SL.p * 100}%"></i></div></div>`,
    gone: `<div class="st bad" ${tip('Its project is not where it was. The prepared copy still plays')}><span>Project not found</span><button class="slbtn" data-act="slfind" data-v="${i}">Find…</button></div>`,
    lost: `<div class="st bad"><span>Not found, not prepared</span><button class="slbtn" data-act="slfind" data-v="${i}">Find…</button></div>` })[st];
  const rows = SL.list.map(([id, st, then], i) => { const s = SLSONGS[id], last = i === SL.list.length - 1;
    return `<div class="slrow ${SL.drag === i ? 'drag' : ''}" data-slrow="${i}"><span class="gr">${ic('grip')}</span><span class="no">${i + 1}</span><div><b>${esc(s.n)}</b><small><em>${s.arr}</em> · ${slTime(slSecs(s))} · ${s.bpm} bpm${s.note ? ` · ${s.note}` : ''}</small></div>${sign(st, i)}</div>
      ${last ? '' : `<button class="slthen" data-act="slthen" data-v="${i}" ${tip('What happens after this song: click to change')}>${SLTHEN.find(t => t[0] === then)[1]}</button>`}`; }).join('');
  const todo = SL.list.filter(x => ['old', 'new'].includes(x[1])).length, lost = SL.list.some(x => x[1] === 'lost'), can = SL.list.every((_, i) => slPlayable(i));
  return `<div class="titlebar"><span class="lights"><i data-act="slclose"></i><i></i><i></i></span>Setlist · Friday at the Harbour</div>
    <div class="slb">${rows}${SL.why ? `<div class="slwhy"><span>${SL.why}</span>${lost ? '<button class="slbtn" data-act="slskip">Play without it</button>' : ''}</div>` : '<div style="height:10px"></div>'}</div>
    <div class="sf"><button class="slbtn" data-act="sladd">Add a song…</button><button class="slbtn" data-act="slcount" ${tip('Counted with the song’s own click before each song')}>Count-in: ${['off', '1 bar', '2 bars'][SL.count]}</button><span style="flex:1;text-align:right;color:var(--dim)">${slTime(SL.list.reduce((t, x) => t + slSecs(SLSONGS[x[0]]), 0))}</span>
      ${todo ? `<button class="slbtn ${can ? '' : 'go'}" data-act="slprep">Prepare ${todo} song${todo > 1 ? 's' : ''}</button>` : ''}<button class="slbtn go ${can ? '' : 'off'}" data-act="slgo">Go on stage</button></div>`;
}

// where the song is: the part, its bar and beat
function slWhere() { const s = slSong(SL.at); let b = SL.bar, i = 0; while (i < s.parts.length - 1 && b >= s.parts[i][1]) { b -= s.parts[i][1]; i++; } return { s, i, b, p: s.parts[i] }; }
const slNextLine = () => { const n = slSong(SL.at + 1), t = SL.list[SL.at][2]; return n ? `Next song <b>${esc(n.n)}</b><span class="sp"></span>${{ wait: 'waits for you', on: 'straight on', 10: 'after 10 seconds' }[t]}` : 'Last song of the show'; };
function slStage() {
  const top = (a, b) => `<div class="top"><b>${a}</b><span>${b}</span><span class="sp"></span><span class="m">21:14</span><button data-act="slstop" class="${SL.sure ? 'sure' : ''}">${SL.state === 'play' ? SL.sure ? 'Again to stop' : 'Stop' : 'Leave the stage'}</button></div>`;
  if (SL.over) return `${top('Friday at the Harbour', '')}<div class="wait"><small>${SL.list.length} songs played</small><h1>That was the show</h1><p class="go">Press for ${esc(slSong(0).n)} again</p></div><div class="next"></div>`;
  const s = slSong(SL.at), no = `${SL.at + 1} of ${SL.list.length}`;
  if (SL.state !== 'play') return `${top('Friday at the Harbour', no)}<div class="wait"><small>${SL.state === 'gap' ? `In ${Math.ceil(SL.gap)} seconds` : 'Next'}</small><h1>${esc(s.n)}</h1><p><b>${s.bpm} bpm</b> · ${s.key}${s.note ? ` · <b>${s.note}</b>` : ''}</p><p>Starts with ${s.parts[0][0]}${SL.count ? `, ${SL.count === 1 ? '1 bar' : '2 bars'} counted in` : ''}</p><p class="go">${SL.state === 'gap' ? 'Press to start now' : 'Press to start'}</p></div><div class="next">${slNextLine()}</div>`;
  if (SL.left > 0) { const k = 4 - (Math.ceil(SL.left * 4 - 1e-6) - 1) % 4; // the count-in
    return `${top(esc(s.n), no)}<div class="mid"><div class="now"><h1>Count-in</h1><div class="left"><strong>${k}</strong></div></div><div class="then now1"><small>Then</small><h2>${s.parts[0][0]}</h2><p>${s.parts[0][1]} bars</p></div></div>${slForm(s, -1, 0)}<div class="next">${slNextLine()}</div>`; }
  const { i, b, p } = slWhere(), left = Math.max(1, Math.ceil(p[1] - b - 1e-6)), n = s.parts[i + 1], beats = slBeats(p), beat = Math.floor(b % 1 * beats + 1e-6);
  const meter = q => q && q[2] ? `${q[2]}/8` : '4/4', other = n && meter(n) !== meter(p);
  return `${top(esc(s.n), no)}<div class="mid"><div class="now"><h1>${p[0]}</h1><div class="left"><strong>${left}</strong><span>${left === 1 ? 'last bar' : 'bars left'}</span></div><div class="beats">${Array.from({ length: beats }, (_, k) => `<i class="${k <= beat ? 'on' : ''}"></i>`).join('')}</div></div>
    <div class="then ${left === 1 ? 'now1' : ''}"><small>${n ? 'Then' : 'Then the song ends'}</small>${n ? `<h2>${n[0]}</h2><p>${n[1]} bars${other ? `, <em>in ${meter(n)}</em>` : ''}</p>` : `<h2>${slSong(SL.at + 1) ? esc(slSong(SL.at + 1).n) : 'The end'}</h2>`}</div></div>${slForm(s, i, b / p[1])}<div class="next">${slNextLine()}</div>`;
}
const slForm = (s, i, f) => `<div class="form">${s.parts.map((p, k) => `<div class="${k === i ? 'on' : ''}" style="flex:${p[1]}">${k <= i ? `<i style="width:${k < i ? 100 : f * 100}%"></i>` : ''}<span>${p[0]}</span></div>`).join('')}</div>`;

function slDraw() {
  if (SL.open && !SL.stage) { const d = document.createElement('div'); d.className = 'slw'; d.innerHTML = slList(); win.appendChild(d); }
  if (SL.stage) { const d = document.createElement('div'); d.className = 'sg'; d.innerHTML = slStage(); win.appendChild(d); }
}
{ const was = drawOverlays; drawOverlays = () => { was(); slDraw(); }; } // eslint-disable-line no-func-assign
const slAgain = () => { const d = win.querySelector('.sg'); if (d) d.innerHTML = slStage(); };

// One pedal: it starts what is named on the stage. While a song plays it does nothing, so a stray foot cannot spoil it.
function slGo() {
  if (SL.over) { Object.assign(SL, { over: false, at: 0, state: 'wait' }); return slAgain(); }
  if (SL.state === 'play') return;
  Object.assign(SL, { state: 'play', bar: 0, left: SL.count, sure: 0 }); slAgain();
}
function slEnd() {
  const then = SL.list[SL.at][2]; if (!slSong(SL.at + 1)) { SL.over = true; SL.state = 'wait'; return slAgain(); }
  SL.at++; SL.bar = 0; SL.sure = 0; if (then === 'on') Object.assign(SL, { state: 'play', left: 0 }); else Object.assign(SL, { state: then === 'wait' ? 'wait' : 'gap', gap: 10 }); slAgain();
}
function slStop() { // twice while a song plays; the song then waits at its start
  if (SL.state !== 'play') { SL.stage = false; SL.open = true; return render(); }
  if (!SL.sure) { SL.sure = 2; return slAgain(); }
  Object.assign(SL, { state: 'wait', bar: 0, sure: 0 }); slAgain();
}
const slPick = d => { if (SL.state === 'play' || SL.over) return; SL.state = 'wait'; SL.at = clamp(SL.at + d, 0, SL.list.length - 1); slAgain(); };
function slFind(i) { SL.list[i][1] = SL.list[i][1] === 'gone' ? 'ready' : 'new'; SL.why = ''; S.msg = `Found “${slSong(i).n}” in ~/Music/Moody/Old`; render(); }
Object.assign(ACT2, {
  slclose: () => { SL.open = false; render(); }, slfind: v => slFind(+v), slskip: () => { SL.list = SL.list.filter(x => x[1] !== 'lost'); SL.why = ''; render(); },
  slthen: v => { const x = SL.list[+v]; x[2] = SLTHEN[(SLTHEN.findIndex(t => t[0] === x[2]) + 1) % 3][0]; render(); },
  slcount: () => { SL.count = (SL.count + 1) % 3; render(); },
  sladd: () => { if (SL.list.some(x => x[0] === 'boats')) return setMsg('Every song you have open is in it'); SL.list.push(['boats', 'new', 'wait']); render(); },
  slprep: () => { SL.p = 0; const x = SL.list.find(q => ['old', 'new'].includes(q[1])); if (x) x[1] = 'busy'; render(); },
  slgo: () => { if (!SL.list.every((_, i) => slPlayable(i))) return setMsg('Prepare every song first'); Object.assign(SL, { stage: true, at: 0, state: 'wait', bar: 0, over: false }); S.playing = false; render(); },
  slstop: () => slStop(),
});
CMDS.push({ n: 'Setlist…', id: 'setlist.show', k: '', alias: 'show, gig, live, stage, concert', f: () => { S.pal = null; SL.open = true; render(); } });
{ const was = extraTick; extraTick = dt => { was(dt); // eslint-disable-line no-func-assign
  const busy = SL.open && SL.list.find(x => x[1] === 'busy');
  if (busy) { SL.p += dt / 2.5; const i = win.querySelector('.slrow .pr i'); if (i) i.style.width = `${Math.min(1, SL.p) * 100}%`; if (SL.p >= 1) { busy[1] = 'ready'; ACT2.slprep(); } }
  if (!SL.stage) return;
  if (SL.sure && (SL.sure -= dt) <= 0) { SL.sure = 0; slAgain(); }
  if (SL.state === 'gap') { SL.gap -= dt; if (SL.gap <= 0) slGo(); }
  if (SL.state === 'play') { const { s, p } = SL.left > 0 ? { s: slSong(SL.at), p: [0, 0] } : slWhere(), bars = dt * s.bpm / 60 / slBeats(p) * (p[2] === 7 ? 2 : 1);
    if (SL.left > 0) SL.left = Math.max(0, SL.left - bars); else SL.bar += bars; if (SL.bar >= s.parts.reduce((t, q) => t + q[1], 0)) return slEnd(); }
  const seen = `${SL.at}${SL.state}${Math.floor(SL.bar * 14)}${Math.ceil(SL.left * 4)}${Math.ceil(SL.gap)}`; if (seen !== SL.seen) { SL.seen = seen; slAgain(); }
}; }
win.addEventListener('pointerdown', e => { // the stage has the whole window: a press on it is the pedal
  if (SL.stage) { if (!e.target.closest('[data-act]')) { e.stopImmediatePropagation(); slGo(); } return; }
  const r = SL.open && e.target.closest('.slrow'); if (!r || e.target.closest('[data-act]')) return; e.stopImmediatePropagation(); SL.drag = +r.dataset.slrow; r.classList.add('drag');
}, true);
window.addEventListener('pointermove', e => { if (SL.drag == null) return; const over = [...win.querySelectorAll('.slrow')].findIndex(r => { const q = r.getBoundingClientRect(); return e.clientY >= q.top && e.clientY <= q.bottom; });
  if (over < 0 || over === SL.drag) return; const then = SL.list.map(x => x[2]), [x] = SL.list.splice(SL.drag, 1); SL.list.splice(over, 0, x); SL.list.forEach((q, i) => { q[2] = then[i]; }); SL.drag = over; render(); });
window.addEventListener('pointerup', () => { if (SL.drag != null) { SL.drag = null; render(); } });
win.addEventListener('keydown', e => { if (!SL.stage) return; const f = { ' ': slGo, Enter: slGo, Escape: slStop, ArrowRight: () => slPick(1), ArrowLeft: () => slPick(-1) }[e.key]; e.preventDefault(); e.stopImmediatePropagation(); if (f && !e.repeat) f(); }, true);
{ const was = resetExtras; resetExtras = () => { was(); Object.assign(SL, SL0()); }; } // eslint-disable-line no-func-assign

// ---------- the states ----------
const slDemo = o => { calm(); S.lower = false; S.playing = false; Object.assign(SL, o); };
const slOnStage = o => slDemo({ stage: true, open: true, ...o });
Object.assign(DEMOS, {
  setlist: () => { slDemo({ open: true, list: [['great', 'ready', 'wait'], ['harbour', 'old', 'wait']] }); S.msg = 'Drag a song to another place; a click on the line between two says what happens there'; },
  setstage: () => slOnStage({ state: 'play', bar: 15.2 }),
  setlast: () => slOnStage({ state: 'play', bar: 18.85 }),
  setwait: () => slOnStage({ at: 1, state: 'wait' }),
  setgone: () => { slDemo({ open: true, list: [['great', 'gone', 'wait'], ['harbour', 'ready', '10'], ['boats', 'lost', 'wait']], why: '“The Great Nothing” plays from its prepared copy. “Paper Boats” has none: find it, or play without it.' }); },
});
