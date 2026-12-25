// The mock of the window, 47: talk to Moody (proposal, #agent). One conversation with an agent that knows the song. What it can
// do in one go it does at once, as an undo step. Anything larger it hands to a job that works on a copy of the song while you
// play on, several side by side; what a job made waits to be heard, then you keep it or drop it. Spoken, the conversation is a
// large line at the foot of the lanes, to be read with a guitar in your hands. The words it knows here are a handful (AGI, AGJ).
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.owin[data-ow="agent"] .ot .where { display: none; }
.agw { flex: 1; min-height: 0; display: flex; flex-direction: column; font-size: 12px; background: var(--panel); }
.agjobs { flex: none; border-bottom: 1px solid var(--line); padding: 4px 0; background: var(--bg); }
.agjob { display: grid; grid-template-columns: 14px minmax(0, 1fr) auto; gap: 1px 8px; align-items: center; padding: 5px 10px; } .agjob b { font-weight: 600; } .agjob span { grid-column: 2; font-size: 10.5px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .agjob .sbt { grid-row: 1 / 3; grid-column: 3; }
.agspin { width: 10px; height: 10px; border-radius: 50%; border: 2px solid color-mix(in srgb, var(--accent) 30%, transparent); border-top-color: var(--accent); box-sizing: border-box; animation: agspin 1s linear infinite; } @keyframes agspin { to { transform: rotate(1turn); } }
.agms { flex: 1; min-height: 0; overflow-y: auto; padding: 10px; display: flex; flex-direction: column; gap: 10px; scrollbar-width: thin; }
.agm { line-height: 1.45; overflow-wrap: anywhere; } .agm.me { align-self: flex-end; max-width: 84%; background: var(--btn); border-radius: 9px 9px 2px 9px; padding: 6px 9px; } .agm.me.said::before { content: '“'; } .agm.me.said::after { content: '”'; }
.agm.ai { max-width: 94%; } .agdid { display: flex; align-items: center; gap: 6px; color: var(--dim); font-size: 11px; margin-top: 4px; } .agdid .ic { color: var(--play); } .win .agdid button { color: var(--accent); }
.agres { margin-top: 6px; border: 1px solid var(--line); border-radius: 7px; background: var(--bg); padding: 8px; display: grid; gap: 7px; } .agres.live { border-color: var(--accent); } .agres b { font-weight: 600; } .agres small { font-size: 10.5px; color: var(--dim); }
.agres .ops { display: grid; gap: 2px; } .win .agres .op { display: flex; gap: 7px; align-items: center; text-align: left; padding: 4px 6px; border-radius: 4px; color: var(--dim); } .win .agres .op:hover { background: var(--btnh); } .win .agres .op.on { color: var(--text); background: color-mix(in srgb, var(--accent) 16%, transparent); } .agres .op i { font: 500 10.5px var(--f-mono); }
.agbt { display: flex; gap: 5px; flex-wrap: wrap; } .win .agbt .sbt { height: 24px; font-size: 11px; }
.agtry { display: flex; flex-wrap: wrap; gap: 5px; padding: 0 10px 8px; } .win .agtry button { font-size: 11px; color: var(--dim); border: 1px solid var(--line); border-radius: 12px; padding: 4px 9px; text-align: left; } .win .agtry button:hover { color: var(--text); background: var(--btnh); }
.agft { flex: none; border-top: 1px solid var(--line); padding: 8px 10px 10px; display: grid; gap: 6px; } .agft .on { font-size: 10.5px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .agft .on b { color: var(--text); font-weight: 500; }
.agft input { height: 30px; box-sizing: border-box; width: 100%; padding: 0 9px; border-radius: 6px; border: 1px solid var(--line); background: var(--bg); color: var(--text); font: 12px var(--f-ui); outline: none; } .agft input:focus { border-color: var(--accent); }
.agcap { position: absolute; z-index: 22; left: 264px; bottom: 40px; width: 780px; box-sizing: border-box; padding: 14px 18px 15px; border-radius: 12px; background: var(--panel); border: 1px solid var(--line); box-shadow: var(--shadow); display: grid; gap: 8px; }
.agcap .you { font-size: 15px; line-height: 1.35; color: var(--dim); display: flex; gap: 9px; align-items: baseline; } .agcap .you .ic { align-self: center; color: var(--accent); flex: none; } .agcap .say { font: 600 23px/1.3 var(--f-ui); color: var(--text); text-wrap: balance; } .agcap .more { font-size: 14px; line-height: 1.4; color: var(--dim); }
.agcap .words { display: flex; gap: 8px; margin-top: 3px; } .win .agcap .words button { font: 600 17px var(--f-ui); height: 38px; padding: 0 16px; border-radius: 8px; background: var(--btn); color: var(--text); } .win .agcap .words button:hover { background: var(--btnh); } .win .agcap .words button.hit { background: var(--accent); color: var(--onink); }
.win .agcap .x { position: absolute; right: 8px; top: 8px; color: var(--dim); } .agcap.quiet { width: auto; max-width: 780px; padding: 8px 40px 8px 14px; } .agcap.quiet .x { top: 6px; }
.agzone { position: absolute; z-index: 2; pointer-events: none; box-sizing: border-box; border-radius: 5px; } .agzone.work { border: 1.5px dashed var(--accent); background: repeating-linear-gradient(115deg, color-mix(in srgb, var(--accent) 16%, transparent) 0 8px, transparent 8px 16px); background-size: 200% 100%; animation: agrun 9s linear infinite; } @keyframes agrun { to { background-position: -300px 0; } }
.agzone.res { border: 2px solid var(--accent); background: color-mix(in srgb, var(--lane) 82%, transparent); } .agzone.res.thin { background: color-mix(in srgb, var(--accent) 12%, transparent); } .agzone em { position: absolute; left: -2px; bottom: 100%; font: 600 10.5px/16px var(--f-ui); background: var(--accent); color: var(--onink); padding: 0 6px; border-radius: 4px 4px 0 0; white-space: nowrap; } .agzone svg { position: absolute; inset: 0; width: 100%; height: 100%; }
.win .agst { color: var(--accent); } .win .agst .agspin { width: 9px; height: 9px; border-width: 1.5px; }
.agmic.on { color: var(--accent); background: color-mix(in srgb, var(--accent) 16%, transparent); }
@media (prefers-reduced-motion: reduce) { .agspin, .agzone.work { animation: none; } }
</style>`);

const AG = { live: false, msgs: [], jobs: [], cap: null, cur: null, timers: [], held: null, seq: 1, wrote: '' };
const agAt = (ms, f) => AG.timers.push(setTimeout(f, ms));
const agBars = (a, b) => `bars ${a + 1}–${b}`;
const agRun = () => AG.jobs.filter(j => j.state === 'run'), agWait = () => AG.jobs.filter(j => j.state === 'ready');

// ---------- the jobs it can start here ----------
const agN = (s, p, v = 100) => ({ s, d: .2, p, v });
const AGFILL = [
  [0, 1, 2, 3].flatMap(k => [agN(k, 36), agN(k + .5, 42, 70)]).concat([0, .5, 1, 1.5].map(k => agN(4 + k, 50)), [2, 2.5].map(k => agN(4 + k, 47)), [3, 3.25, 3.5, 3.75].map(k => agN(4 + k, 45, 112))),
  [0, 1, 2, 3].flatMap(k => [agN(k, 36), agN(k + .5, 42, 70)]).concat(Array.from({ length: 16 }, (_, i) => agN(4 + i / 4, 38, 50 + i * 4)), [agN(7.5, 49, 118)]),
  [0, 2, 4].map(k => agN(k, 36)).concat([agN(2, 38), agN(6, 38, 120), agN(6, 36, 120), agN(6, 49, 120)], [0, 1, 2, 3, 4, 5].map(k => agN(k, 51, 80))),
];
const AGJ = {
  tight: { name: 'Tighten the drums', tid: 'drums', a: 2, b: 16, ms: 9500, steps: ['reading 7 items…', 'finding which hits drift…', 'moving 61 of 196 notes…', 'checking them against the bass…'],
    say: 'The drums in Riff 1 are tighter.', more: 'The snare was up to 40 ms late. I moved 61 notes and left the ghost notes where you played them.', label: 'tighter',
    keep: () => 'Tightened 61 notes in EZdrummer 3' },
  fill: { name: 'Fills into Riffage', tid: 'drums', a: 16, b: 18, ms: 6000, steps: ['reading how you play fills…', 'writing the first…', 'writing two more…'],
    say: 'Three fills to hear.', more: 'All in bars 17 and 18, with your kit.', opts: ['Toms, going down', 'A snare roll that opens', 'Half time, then a stop'], label: 'fill',
    keep: i => { const it = ITEMS.drums.find(q => q.a <= 16 && q.b >= 18); if (it) it.notes = AGFILL[i].map(n => ({ ...n })); return `Put “${AGJ.fill.opts[i]}” in bars 17–18`; } },
  tune: { name: 'Tune the second line', tid: 'vox', a: 10, b: 13, ms: 7000, steps: ['finding the sung notes…', 'comparing them with E minor…', 'moving four notes…'],
    say: 'The second line is in tune.', more: 'Four notes moved, the worst was 38 cents flat. The slides between them are still yours.', label: 'tuned',
    keep: () => 'Tuned 4 notes in Vocal' },
  mix: { name: 'A rough balance', ms: 8000, steps: ['measuring every track…', 'comparing Riff 1 with Riffage…', 'setting six faders…'],
    say: 'A rough balance is ready.', more: 'Drums down 2 dB, bass up 1, voice up 1.5. The guitars stay where they are.', label: '',
    keep: () => { byId('drums').vol -= 2; byId('bass').vol += 1; byId('vox').vol += 1.5; return 'Set the faders of 3 tracks'; } },
};

const agTrack = s => T.find(t => new RegExp(`\\b${t.name.split(' ')[0].toLowerCase()}`, 'i').test(s)) || (/drum|kit/i.test(s) ? byId('drums') : /voice|sing|vocal/i.test(s) ? byId('vox') : /guitar/i.test(s) ? byId('gtr') : null);
const agSec = s => SECTIONS.find(q => new RegExp(`\\b${q.n}\\b`, 'i').test(s));
// what one sentence asks for: things done at once (each says what it did), and jobs
function agRead(text) {
  const s = text.replace(/^\s*moody[,: ]*/i, ''), did = [], jobs = [], t = agTrack(s), sec = agSec(s); let undo = null;
  if (/fill/i.test(s)) jobs.push('fill'); if (/tight|timing|quanti|sloppy/i.test(s)) jobs.push('tight'); if (/\btune\b|flat|pitch/i.test(s)) jobs.push('tune'); if (/balance|\bmix\b|levels/i.test(s)) jobs.push('mix');
  if (jobs.length) return { did, jobs };
  if (/(delete|remove|throw).*(take|file)/i.test(s)) return { did, jobs, ask: true };
  if (/\bundo\b|take (that|it) back/i.test(s)) return { did, jobs, undo: true };
  if (/\bstop\b|\bpause\b/i.test(s)) { S.playing = S.recording = false; did.push('Stopped'); return { did, jobs }; }
  const flip = (k, v) => { const was = t[k]; t[k] = v; undo = () => { t[k] = was; }; };
  if (/\bmute\b/i.test(s) && t) { flip('mute', !/unmute/i.test(s)); did.push(`${t.mute ? 'Muted' : 'Unmuted'} ${t.name}`); }
  if (/\bsolo\b/i.test(s) && t) { flip('solo', true); did.push(`Soloed ${t.name}`); }
  if (/louder|softer|quieter|\bup\b|\bdown\b/i.test(s) && t) { const m = /(\d+(?:\.\d+)?)\s*(?:db|decibel)?/i.exec(s), d = (m ? +m[1] : 2) * (/softer|quieter|down/i.test(s) ? -1 : 1); flip('vol', t.vol + d); did.push(`${t.name} to ${dbText(t.vol)} dB`); }
  if (/\bloop\b/i.test(s)) { const q = sec || SECTIONS[1]; S.range = { a: q.a, b: q.b, on: true }; S.loop = true; did.push(`Looping ${q.n}`); }
  if (/\bplay\b|\bloop\b/i.test(s)) { if (sec || /loop/i.test(s)) S.pos = (sec || SECTIONS[1]).a; S.playFrom = S.pos; S.playing = true; if (!/loop/i.test(s)) did.push(sec ? `Playing from ${sec.n}` : 'Playing'); }
  return { did, jobs, back: undo };
}

// ---------- the conversation ----------
const agSay = m => { AG.msgs.push({ who: 'ai', ...m }); return AG.msgs[AG.msgs.length - 1]; };
function agAsk(text, spoken) {
  text = text.trim(); if (!text) return; AG.wrote = '';
  const w = agWait(), j = AG.cur && AG.cur.state === 'ready' ? AG.cur : w[0];
  if (S.recording) { AG.held = text; AG.cap = { quiet: true, you: text, more: 'Answered after this take' }; return render(); }
  AG.msgs.push({ who: 'me', text, spoken });
  const r = text.replace(/^\s*moody[,: ]*/i, '').toLowerCase().replace(/[.!]$/, '');
  if (j && /^(listen|let me hear|hear it)/.test(r)) return agListen(j.id);
  if (j && /^(next|another|the other)/.test(r)) return agNext(j.id);
  if (j && /^(keep|use) (it|that)|^keep$/.test(r)) return agKeep(j.id);
  if (j && /^(drop|no$|forget)/.test(r)) return agDrop(j.id);
  const q = agRead(text);
  if (q.ask) { agSay({ text: 'That takes three recordings off your disk, and undo does not bring those back. Shall I?', yes: ['Remove 3 files', 'Leave them'] }); AG.cap = spoken ? { you: text, say: 'That takes three recordings off your disk. Shall I?', more: 'Undo does not bring those back.', words: [['Remove them', 'agyes', '1'], ['Leave them', 'agyes', '']] } : null; }
  else if (q.undo) agUndo();
  else if (q.jobs.length) {
    q.jobs.forEach(agStart); const both = q.jobs.includes('fill') && q.jobs.includes('tight');
    const say = q.jobs.length > 1 ? `On it, ${['', '', 'two', 'three', 'four'][q.jobs.length]} jobs side by side.` : 'On it.', more = both ? 'I keep the tightening out of bars 17 and 18, the fill goes there. Play on if you like.' : 'Play on if you like. I will say when there is something to hear.';
    agSay({ text: `${say} ${more}` }); AG.cap = spoken ? { you: text, say, more } : null;
  } else if (q.did.length) { agSay({ text: '', did: q.did.join(', '), back: q.back }); AG.cap = spoken ? { you: text, say: q.did.join(', ') + '.' } : null; S.msg = q.did.join(', '); if (spoken) agFade(3500); }
  else { const say = 'This mock knows a handful of sentences. The ones under here work.'; agSay({ text: say }); AG.cap = spoken ? { you: text, say } : null; }
  render();
}
const agFade = ms => { const c = AG.cap; agAt(ms, () => { if (AG.cap === c) { AG.cap = null; render(); } }); };
function agStart(k) {
  const J = AGJ[k], j = { id: AG.seq++, k, ...J, state: 'run', step: 0, opt: 0 }; AG.jobs.push(j);
  J.steps.forEach((_, i) => i && agAt(J.ms * i / J.steps.length, () => { if (j.state === 'run') { j.step = i; render(); } }));
  agAt(J.ms, () => agReady(j)); return j;
}
function agReady(j) {
  if (j.state !== 'run') return; j.state = 'ready'; agSay({ job: j });
  if (!S.recording && !(AG.cur && AG.cur.state === 'ready')) agShow(j); render();
}
const agWords = j => [[j.hearing ? (j.without ? 'With it' : 'Without it') : 'Listen', 'aghear'], ...(j.opts ? [['Next one', 'agnext']] : []), ['Keep it', 'agkeep'], ['Drop it', 'agdrop']].map(([n, a]) => [n, a, j.id]);
function agShow(j, you) { AG.cur = j; if (!S.task.agent || you) AG.cap = { you, job: j }; }
function agListen(id, hold) {
  const j = AG.jobs.find(q => q.id === +id); if (!j || j.state !== 'ready') return;
  if (j.hearing && !hold) j.without = !j.without; else { AG.jobs.forEach(q => { q.hearing = false; }); j.hearing = true; j.without = false; AG.was = AG.was || { range: S.range, loop: S.loop, pos: S.pos, playing: S.playing }; const a = j.a ?? 2, b = Math.min(j.b ?? 18, a + 6); S.range = { a: Math.max(0, a - 1), b: b + 1, on: true }; S.loop = true; S.pos = S.playFrom = S.range.a; S.playing = true; if (S.pos < S.viewStart || S.pos > S.viewStart + 28) S.viewStart = Math.max(0, S.pos - 6); }
  if (AG.cap || !S.task.agent) AG.cap = { you: AG.cap && AG.cap.you, job: j }; AG.cur = j; S.msg = j.without ? 'As it is in the song now' : `Hearing “${j.opts ? j.opts[j.opt] : j.name}”: nothing is changed yet`; render();
}
function agNext(id) { const j = AG.jobs.find(q => q.id === +id); if (!j || !j.opts) return; j.opt = (j.opt + 1) % j.opts.length; agListen(j.id, true); }
function agEnd(j, state) { j.state = state; j.hearing = false; if (AG.was) { Object.assign(S, AG.was); AG.was = null; } /* back to where you were */ const nx = agWait()[0]; AG.cur = nx || null; return nx; }
function agKeep(id) {
  const j = AG.jobs.find(q => q.id === +id); if (!j || j.state !== 'ready') return; const was = JSON.stringify(ITEMS.drums.map(i => i.notes || null)), vols = T.map(t => t.vol), what = AGJ[j.k].keep(j.opt), nx = agEnd(j, 'kept');
  j.did = what; j.back = () => { JSON.parse(was).forEach((n, i) => { if (ITEMS.drums[i]) ITEMS.drums[i].notes = n || undefined; }); T.forEach((t, i) => { t.vol = vols[i]; }); j.state = 'undone'; }; S.msg = what; AG.last = j;
  if (AG.cap) AG.cap = nx ? { job: nx, kept: `Kept: ${j.opts ? j.opts[j.opt].toLowerCase() : j.label || 'the balance'}. Next:` } : { say: 'Kept. Undo takes it back.' }; if (AG.cap && !nx) agFade(3500); render();
}
function agDrop(id) { const j = AG.jobs.find(q => q.id === +id); if (!j) return; const nx = agEnd(j, 'dropped'); S.msg = `Dropped “${j.name}”: the song is as it was`; if (AG.cap) { AG.cap = nx ? { job: nx, kept: 'Dropped. Next:' } : { say: 'Dropped. The song is as it was.' }; if (!nx) agFade(3000); } render(); }
function agUndo() { const m = [...AG.msgs].reverse().find(q => q.back && !q.undone), j = AG.last; if (m) { m.back(); m.undone = true; agSay({ text: `Taken back: ${m.did}.` }); } else if (j && j.state === 'kept') { j.back(); agSay({ text: `Taken back: ${j.did}.` }); } else agSay({ text: 'There is nothing of mine to take back.' }); AG.cap = AG.cap ? { say: 'Taken back.' } : null; }

// ---------- drawn ----------
function agResult(j) {
  const live = j.state === 'ready';
  return `<div class="agres ${live && AG.cur === j ? 'live' : ''}"><div><b>${esc(j.say)}</b> ${esc(j.more)}</div>${j.opts && live ? `<div class="ops">${j.opts.map((n, i) => `<button class="op ${i === j.opt ? 'on' : ''}" data-act="agopt" data-v="${j.id}:${i}" ${tip('Hear this one')}><i>${i + 1}</i>${esc(n)}</button>`).join('')}</div>` : ''}
    ${live ? `<div class="agbt">${sbt(j.hearing ? (j.without ? 'With it' : 'Without it') : 'Listen', j.hearing, 'aghear', j.id, tip(j.hearing ? 'Switch between the song with it and without it' : 'Plays the song with it: nothing is changed yet', '', 'job.listen'))}${sbt('Keep it', false, 'agkeep', j.id, tip('Into the song, as one undo step', '', 'job.keep'))}${sbt('Drop it', false, 'agdrop', j.id, tip('The song stays as it is', '', 'job.drop'))}</div>` : `<small>${j.state === 'kept' ? `${esc(j.did)} · one undo step` : j.state === 'undone' ? 'Taken back' : 'Dropped'}</small>`}</div>`;
}
const AGTRY = ['Tighten the drums and give me three fills into Riffage', 'Loop Riffage', 'Bass 2 dB down', 'Tune the second line', 'Delete the takes I don’t use'];
function agPanel() {
  const I = cmInfo({ tgt: cmTarget('') }), jobs = agRun();
  return `<div class="agw" data-zone="agent">${jobs.length ? `<div class="agjobs">${jobs.map(j => `<div class="agjob"><i class="agspin"></i><b>${esc(j.name)}</b>${sbt('Stop', false, 'agstop', j.id, tip('Stop this job: the song stays as it is', '', 'job.stop'))}<span>${esc(j.steps[j.step])}</span></div>`).join('')}</div>` : ''}
    <div class="agms">${AG.msgs.map(m => m.who === 'me' ? `<div class="agm me ${m.spoken ? 'said' : ''}">${esc(m.text)}</div>` : m.job ? `<div class="agm ai">${agResult(m.job)}</div>` : `<div class="agm ai">${esc(m.text || '')}${m.did ? `<div class="agdid">${ic('sel', 's12')}${esc(m.did)}${m.back ? (m.undone ? ' · taken back' : ` · <button data-act="agback" data-v="${AG.msgs.indexOf(m)}">Undo</button>`) : ''}</div>` : ''}${m.yes ? `<div class="agbt" style="margin-top:6px">${m.yes.map((y, i) => sbt(y, false, 'agyes', i ? '' : '1')).join('')}</div>` : ''}</div>`).join('') || '<div class="agm ai" style="color:var(--dim)">Say what you want to hear. Small things happen at once; bigger ones I work out beside you, and you hear them before they go in.</div>'}</div>
    <div class="agtry">${AGTRY.map(s => `<button data-act="agsay" data-v="${esc(s)}">${esc(s)}</button>`).join('')}</div>
    <div class="agft"><div class="on" ${tip('What “this” and “here” mean: what is selected, else the time range, else the bar at the playhead')}>“This” is <b>${esc(I.what)}</b> · ${esc(I.sub)}</div><input class="agin" placeholder="Ask, or say “Moody, …”" autocomplete="off" value="${esc(AG.wrote)}"></div></div>`;
}
function agCapHTML() {
  const c = AG.cap; if (!c) return ''; const j = c.job && c.job.state === 'ready' ? c.job : null;
  const words = j ? agWords(j) : c.words || [], say = c.say ? c.say : j ? (j.hearing && j.opts ? `${j.opt + 1} of ${j.opts.length}: ${j.opts[j.opt]}` : j.say) : '', more = j ? (j.hearing ? (j.without ? 'As it is in the song now.' : 'Playing with it. Nothing is changed yet.') : j.more) : c.more;
  return `<button class="b x" data-act="agcapx" ${tip('Away with it — it stays in the conversation', 'Esc')}>${ic('close', 's12')}</button>${c.you ? `<div class="you">${ic('mic')}<span>${esc(c.you)}</span></div>` : ''}${j && c.kept && !j.hearing ? `<div class="more">${esc(c.kept)}</div>` : ''}${say ? `<div class="say">${esc(say)}</div>` : ''}${more ? `<div class="more">${esc(more)}</div>` : ''}${words.length ? `<div class="words">${words.map(([n, a, v]) => `<button class="${c.hit === n ? 'hit' : ''}" data-act="${a}" data-v="${v}" ${tip(`Say “${n.toLowerCase()}”, or press it`)}>${n}</button>`).join('')}</div>` : ''}`;
}
function agDrawCap() { let el = win.querySelector('.agcap'); const h = agCapHTML(); if (!h) { if (el) el.remove(); return; } if (!el) { el = document.createElement('div'); win.appendChild(el); } el.className = 'agcap' + (AG.cap.quiet ? ' quiet' : ''); el.innerHTML = h; }
function agZones() { // over the lanes: where a job is at work, and what a finished one would put there
  const rows = win.querySelector('.rows'); if (!rows) return; rows.querySelectorAll('.agzone').forEach(e => e.remove());
  const hw = parseInt(getComputedStyle(win).getPropertyValue('--hw'));
  AG.jobs.filter(j => j.tid && (j.state === 'run' || j.state === 'ready')).forEach(j => { const r = (S._rows || []).find(q => q.kind === 'track' && q.t.id === j.tid); if (!r) return;
    const x0 = Math.max(0, (j.a - S.viewStart) * PXB), x1 = (j.b - S.viewStart) * PXB; if (x1 <= 4) return; if (j.state === 'ready' && j.without) return;
    const d = document.createElement('div'); d.className = `agzone ${j.state === 'run' ? 'work' : 'res'} ${j.opts ? '' : 'thin'}`; d.style.cssText = `left:${hw + x0}px;top:${r.y + 1}px;width:${x1 - x0 - 1}px;height:${r.h - 3}px`;
    if (j.state === 'ready') d.innerHTML = `<em>${j.opts ? `${j.label} ${j.opt + 1} of ${j.opts.length}` : j.label}</em>` + (j.opts ? `<svg viewBox="0 0 80 40" preserveAspectRatio="none">${AGFILL[j.opt].map(n => `<rect x="${n.s * 10 + .6}" y="${38 - (n.p - 34) * 1.9}" width="1.8" height="4" fill="var(--t4)" opacity="${.4 + n.v / 200}"/>`).join('')}</svg>` : '');
    rows.appendChild(d); });
}
{
  const windowsWas = drawWindows; drawWindows = () => { windowsWas(); if (S.task.agent) owin('agent', 'Talk to Moody', S.task.agent, 360, 600, agPanel(), 'task'); };
  const lanesWas = drawLanes; drawLanes = () => { lanesWas(); agZones(); };
  const renderWas = render;
  render = () => { const old = win.querySelector('.agms'), low = !old || old.scrollHeight - old.scrollTop - old.clientHeight < 60, top = old ? old.scrollTop : 0, inp = win.querySelector('.agin'), foc = inp && document.activeElement === inp;
    if (inp) AG.wrote = inp.value; if (AG.clear) { AG.wrote = ''; AG.clear = false; } renderWas(); agDrawCap();
    const ms = win.querySelector('.agms'); if (ms) ms.scrollTop = low ? ms.scrollHeight : top; if (foc) { const n = win.querySelector('.agin'); if (n) { n.focus({ preventScroll: true }); n.setSelectionRange(n.value.length, n.value.length); } } };
  const statusWas = cmStatus; cmStatus = () => { const r = agRun().length, w = agWait().length; return statusWas() + (r || w ? `<button class="pc agst" data-act="agopen" ${tip('Talk to Moody: what it works on, and what waits to be heard', '⌘6', 'agent.window')}>${r ? '<i class="agspin"></i>' : ic('listen', 's12')}${[r ? `${r} working` : '', w ? `${w} to hear` : ''].filter(Boolean).join(' · ')}</button>` : ''); };
  // the microphone sign is #voice's; until that part of the mock is here, this stands in for it
  const topWas = topPiece; topPiece = id => { const h = topWas(id); return id === 'transport' && AG.live && !/data-piece="voice"|voicesign/.test(h) ? h.replace(/<\/div>\s*$/, `<button class="b agmic on" data-act="toast" data-v="Listening for “Moody, …”" ${tip('Listening for “Moody, …” and your voice commands')}>${ic('mic')}</button></div>`) : h; };
  const closeWas = ACT2.owclose; ACT2.owclose = v => { if (v === 'agent') { S.task.agent = null; return render(); } closeWas(v); };
  const resetWas = resetExtras; resetExtras = () => { resetWas(); AG.timers.forEach(clearTimeout); AG.jobs.forEach(j => { if (j.state === 'kept' && j.back) j.back(); }); if (AG.snap) { const [i, l, c] = AG.snap; ['gl', 'gr'].forEach(k => { [[ITEMS, i], [LANES, l], [COMP, c]].forEach(([to, from]) => { if (from[k]) to[k] = from[k]; else delete to[k]; }); }); } Object.assign(AG, { live: false, snap: null, was: null, msgs: [], jobs: [], cap: null, cur: null, timers: [], held: null, last: null, clear: true }); };
  const tickWas = extraTick; extraTick = dt => { tickWas(dt); if (!S.recording && AG.held) { const t = AG.held; AG.held = null; agAt(900, () => { AG.msgs.push({ who: 'me', text: t, spoken: true }); const say = 'Yes, the last three bars.', more = 'You ran up to 25 ms ahead of the click from bar 12, more on Guitar Left. Say “again” and I give you two bars before it.'; agSay({ text: `${say} ${more}` }); AG.cap = { you: t, say, more }; render(); }); } };
}
Object.assign(ACT2, {
  agopen: () => { S.task.agent = S.task.agent || { x: 900, y: 92 }; AG.cap = null; closeFloats(); render(); }, agsay: v => { AG.clear = true; agAsk(v); }, agcapx: () => { AG.cap = null; render(); },
  aghear: v => agListen(v), agnext: v => agNext(v), agkeep: v => agKeep(v), agdrop: v => agDrop(v), agopt: v => { const [id, i] = v.split(':').map(Number), j = AG.jobs.find(q => q.id === id); j.opt = i; agListen(id, true); },
  agstop: v => { const j = AG.jobs.find(q => q.id === +v); j.state = 'stopped'; agSay({ text: `Stopped “${j.name}”. The song is as it was.` }); render(); },
  agback: v => { const m = AG.msgs[+v]; m.back(); m.undone = true; S.msg = `Undo: ${m.did}`; render(); },
  agyes: v => { AG.msgs.forEach(m => { delete m.yes; }); const say = v ? 'Removed three files.' : 'Left them where they are.'; agSay({ text: say }); if (AG.cap) { AG.cap = { say }; agFade(3000); } render(); },
});
win.addEventListener('keydown', e => {
  if (e.target.classList && e.target.classList.contains('agin')) { e.stopPropagation(); if (e.key === 'Enter') { const t = e.target.value; e.target.value = ''; AG.clear = true; agAsk(t); } if (e.key === 'Escape') { e.preventDefault(); focusWin(); } return; }
  if (e.metaKey && e.key === '6') { e.preventDefault(); e.stopPropagation(); if (S.task.agent) { S.task.agent = null; render(); } else ACT2.agopen(); }
  else if (e.key === 'Escape' && AG.cap) { e.preventDefault(); e.stopPropagation(); ACT2.agcapx(); }
}, true);

// ---------- its states ----------
// a sentence as it is heard, word by word, then what it does
function agHear(ms, text, then) { const w = text.split(' '); w.forEach((_, i) => agAt(ms + i * 170, () => { AG.cap = { ...(AG.cap && AG.cap.job && AG.cap.job.state === 'ready' ? AG.cap : {}), you: w.slice(0, i + 1).join(' ') }; agDrawCap(); })); agAt(ms + w.length * 170 + 350, then || (() => agAsk(text, true))); }
const agCalm = () => { calm(); S.lower = false; S.loop = false; S.range = { a: 18, b: 26, on: false }; S.pos = 2; S.viewStart = 0; AG.live = true; };
Object.assign(DEMOS, {
  agent: () => { agCalm(); S.task.agent = { x: 900, y: 92 };
    AG.msgs.push({ who: 'me', text: 'Bass 2 dB down' }); const b = byId('bass'); agSay({ text: '', did: `Bass to ${dbText(b.vol)} dB`, back: () => {} });
    AG.msgs.push({ who: 'me', text: 'Moody, tighten the drums in Riff 1, and give me three ideas for a fill into Riffage', spoken: true }); agSay({ text: 'On it, two jobs side by side. I keep the tightening out of bars 17 and 18, the fill goes there. Play on if you like.' });
    agStart('tight'); const j = agStart('fill'); agReady(j); S.msg = 'Talk to Moody: ⌘6, or say “Moody, …”'; },
  agentfree: () => { agCalm(); S.msg = 'Hands free: nothing here is clicked';
    agHear(700, 'Moody, tighten the drums in Riff 1, and give me three ideas for a fill into Riffage');
    const say = (ms, text, f) => agHear(ms, text, () => { const j = AG.cur || agWait()[0]; if (!j) return; AG.msgs.push({ who: 'me', text, spoken: true }); f(j.id); if (AG.cap) { AG.cap.you = text; agDrawCap(); } });
    say(13000, 'Listen', agListen); say(17000, 'Next one', agNext); say(21000, 'Keep it', agKeep); },
  agentjobs: () => { agCalm(); S.pos = 4; S.playFrom = 2; S.playing = true; ['tight', 'tune', 'mix', 'fill'].forEach(k => { AGJ[k] && agStart(k); }); S.msg = 'Four jobs at work while the song plays: each shows where it is, and none changes the song'; },
  agentrec: () => { agCalm(); S.pos = 9; S.playFrom = 8; S.recFrom = 8; S.recTo = 9; S._rec = true; S.recording = true; S.playing = true; AG.snap = [{ ...ITEMS }, Object.fromEntries(Object.entries(LANES).map(([k, v]) => [k, v.slice()])), Object.fromEntries(Object.entries(COMP).map(([k, v]) => [k, v.map(q => q.slice())]))]; const j = agStart('fill'); agReady(j); AG.cap = null; S.msg = '';
    agHear(1500, 'Moody, was I early at the end?'); agAt(8000, () => { if (S.recording) { S.recording = false; S.playing = false; render(); } }); },
  agentask: () => { agCalm(); agHear(500, 'Moody, delete the takes I don’t use'); },
});
