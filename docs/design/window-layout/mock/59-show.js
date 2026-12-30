// The mock of the window, 59: a show's files (proposal, #show). Render with a count-in in every file, the click and the
// pedals in the matrix, all pedals in one MIDI file, the programs and controllers by bar beside the names of the files, what is wrong with the
// routing over them, and the files read back once they are written.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.shtabs { display: flex; gap: 4px; margin-bottom: 8px; }
.shcues { display: grid; grid-template-columns: max-content max-content max-content 1fr; column-gap: 12px; }
.shin { color: var(--dim); font-size: 11px; padding: 2px 0 4px; }
.shcues button { display: contents; text-align: left; color: var(--text); font: 12px var(--f-ui); }
.shcues button > * { padding: 4px 0; border-top: 1px solid var(--line); min-width: 0; } .shcues button:hover > * { background: color-mix(in srgb, var(--text) 6%, transparent); }
.shcues .m { font: 11px/18px var(--f-mono); color: var(--dim); } .shcues small { color: var(--dim); font-size: 11px; }
.shcues h6 { grid-column: 1 / -1; margin: 8px 0 3px; font: 600 11px var(--f-ui); color: var(--dim); }
.shnote { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; padding: 6px 10px; border-radius: 6px; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--armed) 45%, var(--line)); background: color-mix(in srgb, var(--armed) 7%, var(--panel)); font-size: 12px; color: var(--text); }
.shnote > span { flex: 1; min-width: 0; }
.shok { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: 11.5px; color: var(--text); } .shok .ic { color: var(--accent); } .shok.bad, .shok.bad .ic { color: var(--armed); }
</style>`);

const LVSHOW = { on: false, tab: 0, count: 1, one: true, muted: false, done: 0, p: 0 };
let LvshSet = null; // the settings of before: a player wants 16 bits at 44.1 kHz
const LvSHPEDAL = { id: 'pedal', name: 'Helix', c: 5, kind: 'midi', parent: null, input: 'MIDI', inst: '', vol: 0, pan: 0, fmt: 'stereo', fx: [], sends: [], out: 'master' };
// the devices, each with its MIDI channel
const LvSHDEV = [LvSHPEDAL, { ...LvSHPEDAL, id: 'delay', name: 'TimeLine', c: 3 }, { ...LvSHPEDAL, id: 'lights', name: 'Lights', c: 1 }], LvSHCH = { pedal: 1, delay: 2, lights: 3 };
const LvshDevs = () => LvSHDEV.filter(t => S.rtick.has(t.id + ':song'));
// where in the song, in bars, the section there, and what is sent
const LvSHCUES = [
  { b: 0, t: 'pedal', s: 'Intro', w: 'Program 5', v: 'Clean' }, { b: 0, t: 'delay', s: 'Intro', w: 'Program 1', v: 'Slapback' }, { b: 0, t: 'lights', s: 'Intro', w: 'Program 2', v: 'Blue' },
  { b: 2, t: 'pedal', s: 'Riff 1', w: 'Program 12', v: 'Big riff' }, { b: 2, t: 'lights', s: 'Riff 1', w: 'Program 7', v: 'Strobe' },
  { b: 10, t: 'pedal', s: 'Riff 1', w: 'CC 4 Wah', v: '0 to 127 in 2.0 s' }, { b: 18, t: 'pedal', s: 'Riffage', w: 'Program 14', v: 'Lead' }, { b: 18, t: 'delay', s: 'Riffage', w: 'Program 9', v: 'Long' },
];
const LvshBar = b => b === 0 && LVSHOW.count ? 'count-in' : `${b + 1}.1`, LvshAt = b => { const t = b === 0 ? 0 : (b + LVSHOW.count) * 2; return `${Math.floor(t / 60)}:${(t % 60).toFixed(1).padStart(4, '0')}`; };
const LvshStems = ['gtr', 'drums', 'bass', 'vox', 'fx'];
const LvshTicks = () => new Set([...LvshStems, 'click', ...LvSHDEV.map(t => t.id)].map(t => t + ':song'));
const LvshNames = () => {
  const dev = r => LvSHDEV.some(t => t.id === r), all = [...S.rtick].filter(k => k.endsWith(':song')).map(k => k.split(':')[0]);
  const out = all.filter(r => !LVSHOW.one || !dev(r)).map(r => ({ r, mid: dev(r), n: `Idea - ${r === 'master' ? 'Master' : byId(r).name} - Song.${dev(r) ? 'mid' : 'wav'}` }));
  if (LVSHOW.one && LvshDevs().length) out.push({ r: 'midi', mid: true, n: 'Idea - MIDI - Song.mid', of: LvshDevs().map(t => `${t.name} on channel ${LvSHCH[t.id]}`).join(' · ') });
  return out;
};

// what the ticks and the mix would spoil: each with its track
function LvshNotes() {
  const has = r => S.rtick.has(r + ':song'), out = [];
  if (has('click') && LVSHOW.muted) out.push(['Click is muted: its file will be silent', 'Unmute', 'shunmute']);
  if (LVSHOW.count && !has('click')) out.push(['No click is ticked: the count-in is silent', 'Tick it', 'shclick']);
  const left = LvshStems.filter(r => !has(r));
  if (!has('master') && left.length && left.length < LvshStems.length) out.push([`${left.map(r => byId(r).name).join(', ')} ${left.length === 1 ? 'is' : 'are'} in none of the files`, 'Tick', 'shleft']);
  return out;
}
const LvrenderRenderSh = renderRender;
renderRender = () => { // eslint-disable-line no-func-assign
  if (!LVSHOW.on) return LvrenderRenderSh();
  const d = document.createElement('div'); d.innerHTML = LvrenderRenderSh();
  // the click has a row of its own in the app, above the tracks
  const body = d.querySelector('.rmatrix tbody'), like = body.children[1].cloneNode(true);
  like.children[0].textContent = 'Click'; like.children[0].style.background = '';
  like.querySelectorAll('.rtick').forEach(b => { const v = b.dataset.v.replace(/^[^:]+/, 'click'), on = S.rtick.has(v); b.dataset.v = v; b.classList.toggle('on', on); b.innerHTML = on ? ic('sel', 's12') : ''; });
  body.children[0].after(like);
  const go = d.querySelector('.rgo'), names = LvshNames(), notes = LvshNotes();
  go.insertAdjacentHTML('beforebegin', `<div class="rrow"><span>Count-in</span><div>${['Off', '1 bar', '2 bars'].map((o, i) => sbt(o, LVSHOW.count === i, 'shcount', i, tip(i ? 'Every file starts this much earlier: the click counts, the rest is silent' : 'The files start with the music'))).join('')}</div></div><div class="rrow"><span>Devices</span><div>${['One .mid', 'One each'].map((o, i) => sbt(o, LVSHOW.one === !i, 'shone', i, tip(i ? 'A MIDI file for every track that plays to a pedal' : 'All pedals in one MIDI file, each on its own channel, for a player that takes one'))).join('')}</div></div>`);
  go.textContent = `Render ${names.length} file${names.length === 1 ? '' : 's'}`;
  const cues = LvSHCUES.filter(c => S.rtick.has(c.t + ':song'));
  const tabs = `<div class="shtabs">${sbt(`Files · ${names.length}`, LVSHOW.tab === 0, 'shtab', 0)}${sbt(`Pedal changes · ${cues.length}`, LVSHOW.tab === 1, 'shtab', 1, tip('The programs and controllers the MIDI files send, by bar'))}</div>`;
  const over = notes.map(([t, b, a]) => `<div class="shnote"><span>${esc(t)}</span><button class="sbt" data-act="${a}">${b}</button></div>`).join('');
  const len = f => LVSHOW.done === 2 && f.r === 'click' ? '<span style="color:var(--armed)">silent</span>' : '';
  const list = names.map(f => `<div class="rdone"><div class="rfile">${LVSHOW.done ? '<i class="dot"></i>' : ''}<span class="nm">${esc(f.n)}</span>${len(f)}${LVSHOW.done ? '<a data-act="toast" data-v="Reveals the file in the Finder">Reveal</a>' : ''}</div>${f.of ? `<div class="shin">${esc(f.of)}</div>` : ''}${LVSHOW.done && !f.mid ? (f.r === 'click' && LVSHOW.done === 2 ? '<svg class="rwave"></svg>' : rWave(f.n, -3)) : ''}</div>`).join('');
  const verdict = !LVSHOW.done ? '' : LVSHOW.done === 2 ? `<div class="shok bad">${ic('x', 's12')}Checked: the click’s file is silent. The other files are right</div>`
    : `<div class="shok">${ic('sel', 's12')}<span>Checked: all as long as each other${S.rtick.has('click:song') ? ', the click in place at every section' : ''}${cues.length ? ', the first pedal change and the sections in time' : ''}</span></div>`;
  const cueList = cues.length ? `<div class="shcues">${cues.map(c => `<button data-act="shgo" data-v="${c.b}" ${tip('Go there in the song')}><span class="m">${LvshBar(c.b)}</span><span class="m">${LvshAt(c.b)}</span><span>${esc(byId(c.t).name)}</span><span>${esc(c.w)} · ${esc(c.v)} <small>${esc(c.s)}</small></span></button>`).join('')}</div>` : '<div style="color:var(--dim)">No track with programs or controllers is ticked</div>';
  d.querySelector('.rout').innerHTML = `${over}${tabs}${LVSHOW.tab ? cueList : `<div>Into <span style="color:var(--text)">~/Music/Moody/Idea/Renders</span></div>${list}${verdict}`}`;
  return d.innerHTML;
};
{
  const go = ACT2.rgo, tick = ACT2.rtick;
  Object.assign(ACT2, {
    rgo: (...a) => { if (!LVSHOW.on) return go(...a); LVSHOW.tab = 0; LVSHOW.done = LVSHOW.muted && S.rtick.has('click:song') ? 2 : 1; S.msg = LVSHOW.done === 2 ? 'Rendered, and one file is not right' : 'Rendered, read back and right'; render(); },
    rtick: (...a) => { LVSHOW.done = 0; return tick(...a); },
    shcount: v => { LVSHOW.count = +v; LVSHOW.done = 0; S.msg = +v ? `Every file starts ${v} bar${+v > 1 ? 's' : ''} before the music` : 'The files start with the music'; render(); },
    shone: v => { LVSHOW.one = !+v; LVSHOW.done = 0; S.msg = +v ? 'A MIDI file for each device' : 'All devices in one MIDI file, each on its own channel'; render(); },
    shtab: v => { LVSHOW.tab = +v; render(); },
    shunmute: () => { LVSHOW.muted = false; byId('click').mute = false; LVSHOW.done = 0; S.msg = 'Click unmuted'; render(); },
    shclick: () => { S.rtick.add('click:song'); LVSHOW.done = 0; render(); },
    shleft: () => { LvshStems.forEach(r => S.rtick.add(r + ':song')); LVSHOW.done = 0; render(); },
    shgo: v => { S.pos = +v; S.msg = `At bar ${+v + 1}`; render(); },
  });
  const was = resetExtras; resetExtras = () => { was(); Object.assign(LVSHOW, { on: false, tab: 0, count: 1, one: true, muted: false, done: 0 }); if (LvshSet) { S.rset = LvshSet; LvshSet = null; } byId('click').mute = false; LvSHDEV.forEach(d => { const i = T.findIndex(t => t.id === d.id); if (i >= 0) T.splice(i, 1); delete ITEMS[d.id]; }); }; // eslint-disable-line no-func-assign
}
const LvshOpen = () => { rPlusDemo(); [...LvSHDEV].reverse().forEach(d => { addTrackAfter('fx', { ...d }); ITEMS[d.id] = ITEMS[d.id] || []; }); LVSHOW.on = true; LvshSet = S.rset; S.rset = { ...S.rset, Bits: 0, Rate: 1 }; S.rtick = LvshTicks(); TASKS.render[2] = 620; S.task.render.y = 40; };
Object.assign(DEMOS, {
  show: () => { LvshOpen(); S.msg = 'The Show preset: the stems, the click and one MIDI file for all pedals, counted in together'; },
  showcues: () => { LvshOpen(); LVSHOW.tab = 1; S.msg = 'What every pedal gets, by bar, and when in the file'; },
  showwrong: () => { LvshOpen(); LVSHOW.muted = true; byId('click').mute = true; S.rtick.delete('bass:song'); S.msg = 'Two things would spoil the set'; },
  showdone: () => { LvshOpen(); LVSHOW.done = 1; S.msg = 'Rendered, read back and right'; },
  showbad: () => { LvshOpen(); LVSHOW.muted = true; byId('click').mute = true; LVSHOW.done = 2; S.msg = 'Rendered, and one file is not right'; },
});
