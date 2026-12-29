// The mock of the window, 60: two versions of a song side by side (proposal, #whatchanged). Their sections are matched
// and drawn over each other, what differs is said in a musician's words, the same passage is heard in either, and a
// section or a track is brought back as one undo step. ⌥⌘S asks for the name of the version it leaves behind.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.cvw { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--panel); font-size: 12px; position: relative; }
.cvtop { display: grid; grid-template-columns: 148px 1fr; gap: 0 10px; padding: 12px 14px 8px; align-items: center; }
.cvver { all: unset; box-sizing: border-box; display: grid; align-content: center; height: 34px; padding: 0 8px; border-radius: 5px; cursor: pointer; line-height: 1.25; min-width: 0; }
.cvver:hover { background: var(--btn); } .cvver b { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .cvver span { font-size: 10.5px; color: var(--dim); }
.cvmap { display: block; width: 100%; height: 104px; overflow: visible; } .cvmap [data-act] { cursor: pointer; }
.cvmap text { font: 500 11px var(--f-ui); fill: var(--text); pointer-events: none; } .cvmap .m { font: 10px var(--f-mono); fill: var(--dim); }
.cvhear { display: flex; align-items: center; gap: 10px; padding: 0 14px 10px; border-bottom: 1px solid var(--line); }
.cvseg { display: flex; background: var(--groove); border-radius: 7px; padding: 3px; flex: none; }
.cvseg button { all: unset; box-sizing: border-box; height: 24px; padding: 0 12px; border-radius: 5px; font-size: 12px; color: var(--dim); cursor: pointer; }
.cvseg button.on { background: var(--accent); color: var(--bg); font-weight: 600; } .cvseg button.then.on { background: var(--ref); color: #fff; }
.cvhear .w { flex: 1; min-width: 0; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .cvhear .w b { color: var(--text); font-weight: 600; }
.cvlist { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 14px 12px; scrollbar-width: thin; }
.cvlist h6 { display: flex; align-items: center; gap: 8px; margin: 10px 0 2px; font: 600 12px/22px var(--f-ui); } .cvlist h6 i { width: 8px; height: 8px; border-radius: 2px; } .cvlist h6 small { font: 11px var(--f-ui); color: var(--dim); flex: 1; }
.cvrow { display: grid; grid-template-columns: 104px 1fr max-content; gap: 10px; padding: 4px 8px 4px 16px; border-radius: 4px; cursor: pointer; line-height: 1.35; }
.cvrow:hover, .cvrow.on { background: var(--btn); } .cvrow .t { color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .cvrow .b { font: 10.5px/17px var(--f-mono); color: var(--dim); }
.cvfoot { display: flex; align-items: center; gap: 4px; padding: 7px 14px; border-top: 1px solid var(--line); color: var(--dim); font-size: 11px; } .cvfoot span { flex: 1; }
.cvback { border-top: 1px solid var(--line); background: var(--groove); padding: 12px 14px; display: grid; gap: 9px; }
.cvback h5 { margin: 0; font: 600 13px var(--f-ui); } .cvback p { margin: 0; line-height: 1.4; } .cvback .cvr { display: flex; align-items: center; gap: 4px; } .cvback .cvr:not(.end) > span:first-child { width: 62px; color: var(--dim); flex: none; } .cvback .end { justify-content: flex-end; } .cvback .end span { flex: 1; width: auto; font-size: 11px; }
.cvmenu { position: absolute; z-index: 5; left: 14px; top: 50px; width: 300px; padding: 5px; border-radius: 7px; background: var(--panel); box-shadow: var(--shadow), 0 0 0 1px var(--line); }
.cvmenu button { all: unset; box-sizing: border-box; display: flex; gap: 8px; width: 100%; padding: 5px 8px; border-radius: 4px; cursor: pointer; } .cvmenu button:hover { background: var(--btn); } .cvmenu b { flex: 1; font-weight: 500; } .cvmenu small { color: var(--dim); font-size: 11px; } .cvmenu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
.cvname { flex: 1; display: grid; align-content: start; gap: 10px; padding: 16px; background: var(--panel); font-size: 12px; } .cvname input { font: 13px var(--f-ui); color: var(--text); background: var(--groove); border: 1px solid var(--accent); border-radius: 5px; padding: 6px 9px; outline: none; } .cvname p { margin: 0; color: var(--dim); line-height: 1.45; } .cvname .cvr { display: flex; gap: 6px; justify-content: flex-end; }
.owin[data-ow="cvname"] .ot .where { display: none; }
.win.hearthen .rows { opacity: .45; } .win.hearthen .playhead { opacity: .5; }
</style>`);

const CVERS = [['Before rehearsal', 'Idea', '12 Dec 19:40'], ['First idea', 'Idea 0', '28 Nov 21:10'], ['Idea 1b', 'no name', '5 Dec 21:15']];
// the sections of the older version, in bars; the newer one's are the song's own
const CVTHEN = [{ id: 'intro', n: 'Intro', c: 4, a: 0, b: 2 }, { id: 'riff1', n: 'Riff 1', c: 0, a: 2, b: 18 }, { id: 'bridge', n: 'Bridge', c: 2, a: 18, b: 22 }, { id: 'riffage', n: 'Riffage', c: 1, a: 22, b: 26 }];
const CVNOW = () => SECTIONS.filter(s => !s.of).map(s => ({ id: s.id, n: s.n, c: s.c, a: s.a, b: CV.back.has('s:' + s.id) && s.id === 'riffage' ? s.a + 4 : s.b }));
const CVCH = [ // section, track, what in words, where
  { s: '', t: '', w: 'Tempo 116 → 120, and 132 in Riffage', at: 0 },
  { s: 'riff1', t: 'gr', w: 'Another take plays: Take 2 where Take 1 was', b: 'bars 10 – 14', at: 9 },
  { s: 'riff1', t: 'bass', w: '6 notes changed, 2 added', b: 'bars 7 – 10', at: 6 },
  { s: 'bridge', t: '', w: 'Taken out: 4 bars, with 3 items', at: 18 },
  { s: 'riffage', t: '', w: '4 bars longer: 4 → 8', at: 18 },
  { s: 'riffage', t: 'gr', w: 'Take 3 added, muted', b: 'bars 19 – 24', at: 18 },
  { s: 'riffage', t: 'vox', w: 'Recorded again', b: 'bars 19 – 25', at: 18 },
  { s: 'mix', t: 'gtr', w: 'Fader up 2 dB: −2.0 → 0.0', at: 0 },
  { s: 'mix', t: 'bass', w: 'Saturator added', at: 0 },
  { s: 'mix', t: 'vox', w: 'Delay bypassed · to FX 3 dB louder', at: 0 },
];
const CV0 = () => ({ then: false, by: 'section', pick: 'riffage', menu: false, ask: null, tempo: 'then', beside: false, back: new Set(), v: 0, i: null });
const CV = CV0();
const cvName = () => CVERS[CV.v][0], cvSec = id => CVTHEN.find(s => s.id === id) || CVNOW().find(s => s.id === id);
const cvLive = c => !CV.back.has('s:' + c.s) && !CV.back.has('t:' + c.t);

// The two songs over each other on one scale, a band from each section to the one it is now
function cvMap() {
  const now = CVNOW(), end = Math.max(CVTHEN[3].b, now[now.length - 1].b), W = 600, X = b => b / end * W;
  const block = (s, y, then) => { const other = (then ? now : CVTHEN).some(o => o.id === s.id), w = X(s.b) - X(s.a) - 2;
    return `<g data-act="cvsec" data-v="${s.id}" ${tip(`Hear ${s.n} in either version`)}><rect x="${X(s.a) + 1}" y="${y}" width="${w}" height="32" rx="4" fill="var(--t${s.c})" fill-opacity="${other ? .3 : .1}" stroke="var(--t${s.c})" stroke-width="${CV.pick === s.id ? 2 : 1}" ${other ? '' : 'stroke-dasharray="4 3"'}/>${w > 34 ? `<text x="${X(s.a) + 8}" y="${y + 14}">${esc(s.n)}</text><text class="m" x="${X(s.a) + 8}" y="${y + 26}">${s.b - s.a} bars</text>` : ''}</g>`; };
  const bands = now.map(n => { const o = CVTHEN.find(q => q.id === n.id); if (!o) return ''; const same = n.b - n.a === o.b - o.a;
    return `<path d="M${X(o.a) + 1} 33L${X(o.b) - 1} 33L${X(n.b) - 1} 71L${X(n.a) + 1} 71Z" fill="var(--t${n.c})" opacity="${CV.pick === n.id ? .28 : .13}"/>${same ? '' : `<text class="m" text-anchor="middle" x="${(X(n.a) + X(n.b) + X(o.a) + X(o.b)) / 4}" y="55" style="fill:var(--text)">${n.b - n.a > o.b - o.a ? '+' : '−'}${Math.abs(n.b - n.a - o.b + o.a)} bars</text>`}`; }).join('');
  const o = CVTHEN.find(s => s.id === CV.pick), n = now.find(s => s.id === CV.pick), f = Math.max(0, S.pos - (n || o).a);
  const ph = (s, y) => s && f <= s.b - s.a ? `<rect class="cvph" x="${X(s.a + f)}" y="${y}" width="1.5" height="38" fill="var(--text)"/>` : '';
  return `<svg class="cvmap" viewBox="0 0 ${W} 104" preserveAspectRatio="none">${bands}${CVTHEN.map(s => block(s, 1, true)).join('')}${now.map(s => block(s, 71, false)).join('')}${CV.then ? ph(o, -2) : ph(n, 68)}</svg>`;
}
function cvList() {
  const live = CVCH.map((c, i) => ({ ...c, i })).filter(cvLive);
  const row = (c, lead) => `<div class="cvrow ${CV.i === c.i ? 'on' : ''}" data-act="cvgo" data-v="${c.i}" ${tip('Go there and hear it in either')}><span class="t">${esc(lead)}</span><span>${esc(c.w)}</span><span class="b">${c.b || ''}</span></div>`;
  const back = (k, what) => sbt('Bring back…', false, 'cvask', k, tip(`${what} as it was in “${cvName()}”, in one undo step`));
  const tn = c => c.t ? byId(c.t).name : '';
  if (CV.by === 'track') {
    const ids = ['', ...T.map(t => t.id)].filter(id => live.some(c => c.t === id));
    return ids.map(id => `<h6>${id ? `<i style="background:var(--t${byId(id).c})"></i>${esc(byId(id).name)}` : 'The song'}<small></small>${id ? back('t:' + id, byId(id).name) : ''}</h6>${live.filter(c => c.t === id).map(c => row(c, c.s === 'mix' ? 'Mix' : c.s ? cvSec(c.s).n : 'Tempo')).join('')}`).join('');
  }
  return [['', 'The whole song'], ['riff1'], ['bridge'], ['riffage'], ['mix', 'Mix']].filter(([s]) => live.some(c => c.s === s)).map(([s, name]) => { const q = !name && cvSec(s);
    return `<h6>${q ? `<i style="background:var(--t${q.c})"></i>${q.n}` : name}<small></small>${q ? back('s:' + s, q.n) : ''}</h6>${live.filter(c => c.s === s).map(c => row(c, tn(c) || (q ? 'Section' : 'Tempo'))).join('')}`; }).join('');
}
// what bringing it back does to the song now, said before it does
function cvAsk() {
  const [k, id] = CV.ask.split(':');
  if (k === 't') { const t = byId(id), keeps = CV.beside ? `${t.name} stays as it is, and one more track plays what it was.` : `Its items, fx, fader and sends as they were.`;
    return `<div class="cvback"><h5>${esc(t.name)} as it was in “${esc(cvName())}”</h5><p>${keeps} Its items go to the same bar of the same section. Riffage has 4 bars more now: they stay empty. What it played in Bridge has no place now and is left out: 1 item.</p>
      <div class="cvr"><span>Put it</span>${sbt('In its place', !CV.beside, 'cvbeside', '')}${sbt('Beside it', CV.beside, 'cvbeside', '1')}</div><div class="cvr end"><span>One undo step</span>${sbt('Cancel', false, 'cvno')}${sbt('Bring it back', true, 'cvyes')}</div></div>`; }
  const s = cvSec(id), gone = id === 'bridge';
  const len = gone ? 'It goes in between Riff 1 and Riffage, where it was: what follows moves 4 bars later.' : id === 'riffage' ? '4 bars instead of 8: what follows moves 4 bars earlier.' : 'As long as it is now: nothing after it moves.';
  return `<div class="cvback"><h5>${s.n} as it was in “${esc(cvName())}”</h5><p>${len} Every track gets what it played there; the mix stays as it is now. ${CV.tempo === 'then' ? 'The song goes at 116 in this section, as it was played.' : 'Notes follow today’s tempo, and recordings are stretched to it.'}</p>
    <div class="cvr"><span>Tempo</span>${sbt('As it was, 116', CV.tempo === 'then', 'cvtempo', 'then')}${sbt(`As now, ${id === 'riffage' ? 132 : 120}`, CV.tempo === 'now', 'cvtempo', 'now')}</div><div class="cvr end"><span>One undo step</span>${sbt('Cancel', false, 'cvno')}${sbt('Bring it back', true, 'cvyes')}</div></div>`;
}
function cvWindow() {
  const p = cvSec(CV.pick), there = CVNOW().some(s => s.id === CV.pick), n = CVCH.filter(cvLive).length;
  return `<div class="cvw"><div class="cvtop"><div style="display:grid;gap:36px"><button class="cvver" data-act="cvmenu" ${tip('Compare with another version')}><b>${esc(cvName())} ▾</b><span>${CVERS[CV.v][2]}</span></button><button class="cvver" style="cursor:default"><b>Now</b><span>${CV.back.size ? 'just changed' : 'the song as it is'}</span></button></div>${cvMap()}</div>
    <div class="cvhear"><span class="cvseg"><button class="then ${CV.then ? 'on' : ''}" data-act="cvthen" data-v="1" ${tip('Hear the passage as it was', 'B')}>${esc(cvName())}</button><button class="${CV.then ? '' : 'on'}" data-act="cvthen" data-v="" ${tip('Hear the passage as it is now', 'B')}>Now</button></span><span class="w"><b>${p.n}</b>${there ? ', the same bar in both' : `: only in ${esc(cvName())}`}</span><kbd>B</kbd></div>
    <div class="cvlist">${n ? cvList() : '<p>Nothing differs</p>'}</div>
    ${CV.ask ? cvAsk() : `<div class="cvfoot"><span>${n} changes. Nothing here changes the song until you bring something back.</span>${sbt('By section', CV.by === 'section', 'cvby', 'section')}${sbt('By track', CV.by === 'track', 'cvby', 'track')}</div>`}
    ${CV.menu ? `<div class="cvmenu">${CVERS.map((v, i) => `<button data-act="cvpick" data-v="${i}"><b>${esc(v[0])}</b><small>${v[1]} · ${v[2]}</small></button>`).join('')}<hr><button data-act="toast" data-v="Any Moody project: what it has in common with this one is matched"><b>Another project…</b></button></div>` : ''}</div>`;
}
const cvNameBox = () => `<div class="cvname"><input class="cvn" value="Before rehearsal" placeholder="Idea"><p>The song as it is now keeps this name, in the folder <b>Idea</b>. You go on in <b>Idea 2</b>, with the recordings shared.</p><div class="cvr">${sbt('Cancel', false, 'owclose', 'cvname')}${sbt('Save the version', true, 'cvsaved')}</div></div>`;
const drawWindowsBeforeCv = drawWindows;
drawWindows = () => { drawWindowsBeforeCv(); // eslint-disable-line no-func-assign
  if (S.wopen.cv) { S.task.cv = S.task.cv || { x: 330, y: 56 }; owin('cv', 'What changed', S.task.cv, 780, 590, cvWindow(), 'task'); }
  if (S.wopen.cvname) { S.task.cvname = S.task.cvname || { x: 520, y: 220 }; owin('cvname', 'Save a new version', S.task.cvname, 380, 184, cvNameBox(), 'task'); } };
const renderBeforeCv = render;
render = () => { renderBeforeCv(); const on = S.wopen.cv && CV.then; win.classList.toggle('hearthen', !!on); if (!on) return; // eslint-disable-line no-func-assign
  const l = win.querySelector('.lcd'); if (l) { l.classList.add('ref'); l.innerHTML = `<div class="col"><span class="lbl">as it was</span><span class="big">${esc(cvName())}</span></div>`; }
  const a = win.querySelector('.arrange'); if (a) a.insertAdjacentHTML('beforeend', `<div class="rfbar" style="bottom:${(win.querySelector('.pinned')?.offsetHeight || 0) + 12}px"><span>You hear <b>${esc(cvName())}</b>, not the song now</span><button data-act="cvthen" data-v="">Back to now</button></div>`); };
function cvStart(id) { CV.pick = id; const n = CVNOW().find(s => s.id === id); if (n) { S.pos = n.a; S.playFrom = n.a; } else CV.then = true; }
Object.assign(ACT2, {
  cvsec: v => { cvStart(v); S.playing = true; render(); },
  cvgo: v => { const c = CVCH[+v]; CV.i = +v; const id = c.s && c.s !== 'mix' ? c.s : 'intro'; cvStart(id); if (id !== 'bridge') S.pos = S.playFrom = c.at; S.msg = `${c.t ? byId(c.t).name + ': ' : ''}${c.w}`; render(); },
  cvthen: v => { if (!v && !CVNOW().some(s => s.id === CV.pick)) cvStart('riffage'); CV.then = !!v; S.msg = v ? `You hear “${cvName()}”` : 'You hear the song now'; render(); },
  cvby: v => { CV.by = v; render(); }, cvmenu: () => { CV.menu = !CV.menu; render(); }, cvpick: v => { CV.v = +v; CV.menu = false; render(); },
  cvask: v => { CV.ask = v; if (v[0] === 's') cvStart(v.slice(2)); render(); }, cvno: () => { CV.ask = null; render(); },
  cvtempo: v => { CV.tempo = v; render(); }, cvbeside: v => { CV.beside = !!v; render(); },
  cvyes: () => { const [k, id] = CV.ask.split(':'), n = k === 't' ? byId(id).name : cvSec(id).n; if (!(k === 't' && CV.beside)) CV.back.add(CV.ask); CV.ask = null; CV.then = false; S.msg = `${n} is as it was in “${cvName()}”. ⌘Z takes it back`; render(); },
  cvsaved: () => { const n = win.querySelector('.cvn').value.trim() || 'Idea'; S.wopen.cvname = false; S.msg = `Kept as “${n}”. You go on in Idea 2`; render(); },
});
win.addEventListener('keydown', e => { if (e.target.tagName === 'INPUT' || !S.wopen.cv || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'b') return; e.preventDefault(); e.stopImmediatePropagation(); ACT2.cvthen(CV.then ? '' : '1'); }, true);
{ // the passage repeats, and the line runs in the version that is heard
  const tickWas = extraTick;
  extraTick = dt => { tickWas(dt); if (!S.wopen.cv || !S.playing) return; const o = CVTHEN.find(s => s.id === CV.pick), n = CVNOW().find(s => s.id === CV.pick), s = CV.then ? o : n, from = (n || o).a; if (s && S.pos - from >= s.b - s.a) S.pos = from; // eslint-disable-line no-func-assign
    const m = win.querySelector('.cvph'); if (m && s) m.setAttribute('x', (s.a + Math.max(0, S.pos - from)) / 26 * 600); };
  const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(CV, CV0()); S.wopen.cv = S.wopen.cvname = false; S.task.cv = S.task.cvname = null; win.classList.remove('hearthen'); }; // eslint-disable-line no-func-assign
}
function cvDemo(set = {}) { calm(); S.lower = false; S.loop = false; S.playing = false; S.wopen.cv = true; Object.assign(CV, set); cvStart(CV.pick); S.msg = 'What changed since “Before rehearsal”'; }
Object.assign(DEMOS, {
  whatchanged: () => cvDemo(),
  whatchangedhear: () => { cvDemo({ then: true }); S.playing = true; S.msg = 'You hear “Before rehearsal”. B goes to the song now, at the same bar'; },
  whatchangedtrack: () => cvDemo({ by: 'track', ask: 't:bass', pick: 'riff1' }),
  whatchangedback: () => cvDemo({ ask: 's:riffage' }),
  whatchangedname: () => { calm(); S.playing = false; S.wopen.cvname = true; S.msg = '⌥⌘S: name the version you leave behind'; },
});
