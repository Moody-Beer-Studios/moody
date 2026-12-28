// The mock of the window, 55: Prepare for sharing (proposal, #sharing). File › Prepare for sharing… makes one file with
// everything the song needs, from a copy: the project you work in is not touched. The window says what goes in, which
// plug-ins the other needs, and can print the tracks that use them to audio. Then it opens the copy by itself, away from
// your files, and says what is still needed. On the other side a track whose plug-in is not there plays its print: a
// waveform beside its name, which switches back.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.shw { width: 640px !important; height: auto !important; max-height: 94%; } .shw .ahd .t { width: auto; }
.shw .bd { padding: 4px 18px 14px; overflow-y: auto; } .shw h6 { margin: 14px 0 4px; font: 600 11px var(--f-ui); color: var(--dim); }
.shw .ln { display: flex; align-items: center; gap: 9px; min-height: 28px; padding: 3px 0; border-top: 1px solid var(--line); font-size: 12px; color: var(--text); }
.shw .ln > .n { flex: 1; min-width: 0; } .shw .ln small { font-size: 11px; color: var(--dim); } .shw .ln .sz { font: 11px var(--f-mono); color: var(--dim); }
.shw .box { width: 14px; height: 14px; flex: none; border-radius: 3px; background: var(--btn); box-shadow: inset 0 0 0 1px var(--line); display: grid; place-items: center; font-size: 10px; color: var(--bg); } .shw .box.on { background: var(--accent); box-shadow: none; } .shw .box.fix { background: none; box-shadow: none; color: var(--dim); }
.shw .bad { color: var(--armed); } .shw .ft { height: 50px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 18px; border-top: 1px solid var(--line); font-size: 12px; color: var(--dim); } .shw .ft .sbt { height: 26px; font-size: 12px; padding: 0 14px; } .shw .ft b { font-weight: 500; color: var(--text); }
.shw .st { display: flex; align-items: center; gap: 9px; height: 30px; font-size: 13px; color: var(--dim); } .shw .st.now, .shw .st.ok { color: var(--text); } .shw .st i { width: 14px; font-style: normal; text-align: center; color: var(--meter); }
.shw .pb { height: 4px; border-radius: 2px; background: var(--groove); overflow: hidden; margin: 8px 0 4px; } .shw .pb i { display: block; height: 100%; background: var(--accent); }
.shw .big { font: 600 15px var(--f-ui); color: var(--text); margin: 14px 0 2px; } .shw p { margin: 2px 0 6px; font-size: 12px; color: var(--dim); line-height: 1.45; }
.hdr .tq.prt { width: 18px; min-width: 0; padding: 0; } .hdr .tq.prt.on { color: var(--accent); background: color-mix(in srgb, var(--accent) 16%, transparent); } .hdr .tq.prt.old { color: var(--armed); background: color-mix(in srgb, var(--armed) 14%, transparent); } .hdr .tq.prt.off { color: var(--faint); }
</style>`);
IC.printed = '<path d="M2 8h1.2M4.8 5.5v5M7 3v10M9.2 5v6M11.4 6.5v3M13 8h1"/>';

const SH = { w: null, other: false, has: false, mode: {}, old: {}, timer: null };
const SHP = [ // the plug-ins from elsewhere, their versions, the tracks that use them
  { n: 'EZdrummer 3', v: '3.0.6 · VST3', t: ['drums'] }, { n: 'Helix Native', v: '3.80 · VST3', t: ['gl', 'gr'] }, { n: 'Surge XT', v: '1.3.4 · CLAP', t: ['bass'] },
];
const shPlug = tid => SHP.find(p => p.t.includes(tid));
const shSize = W => 330 + (W.spare ? 140 : 0) + (W.print ? 96 : 0);
const shName = 'Idea to share.zip';
function shHTML() {
  const W = SH.w, box = (k, on) => `<span class="box ${on ? 'on' : ''}" data-act="shtick" data-v="${k}">${on ? '✓' : ''}</span>`, fix = '<span class="box fix">✓</span>';
  const ln = (b, n, sub, sz = '', act = '') => `<div class="ln" ${act}>${b}<div class="n">${n}${sub ? ` <small>${sub}</small>` : ''}</div><span class="sz">${sz}</span></div>`;
  const head = `<div class="ahd"><div class="t">Prepare for sharing<span class="mono">Idea</span></div></div>`;
  const plugs = SHP.map(p => `<div class="ln"><div class="n">${p.n} <small>${p.v}</small></div><small>${p.t.map(t => byId(t).name).join(', ')}</small></div>`).join('');
  if (W.step === 'ask') return `${head}<div class="bd">
      <h6>What goes in</h6>
      ${ln(fix, 'The song', 'tracks, takes, comments, sections, settings', '1 MB')}
      ${ln(fix, '14 recordings and other files', '2 of them from outside the project', '311 MB')}
      ${ln(fix, '3 files effects play from', 'a response, two drum samples', '18 MB')}
      ${ln(box('spare', W.spare), '6 recordings nothing plays', '', '140 MB', 'data-act="shtick" data-v="spare"')}
      ${W.lost ? `<div class="ln"><span class="box fix bad">!</span><div class="n"><span class="bad">Vocal verse 2.wav is missing</span> <small>Vocal is silent there, for them too</small></div><button class="sbt" data-act="shfind">Find…</button></div>` : ''}
      <h6>Plug-ins the other needs</h6>${plugs}
      ${ln(box('print', W.print), 'Print these tracks to audio too', 'so the song sounds right without the plug-ins', '96 MB', 'data-act="shtick" data-v="print"')}
    </div><div class="ft"><span><b>${shName}</b> · about ${shSize(W)} MB · in ~/Desktop</span><button class="sbt" data-act="toast" data-v="Chooses another folder">Change…</button><span style="flex:1"></span><button class="sbt" data-act="shclose">Cancel</button><button class="sbt on" data-act="shgo">Make it</button></div>`;
  if (W.step === 'run') { const S3 = [...(W.print ? ['Printing 4 tracks to audio'] : []), 'Putting everything in one file', 'Opening the copy without your files, to check it'], at = Math.min(S3.length - 1, Math.floor(W.p * S3.length));
    return `${head}<div class="bd" style="padding-top:12px">${S3.map((s, i) => `<div class="st ${i < at ? 'ok' : i === at ? 'now' : ''}"><i>${i < at ? '✓' : i === at ? '•' : ''}</i>${s}</div>`).join('')}<div class="pb"><i style="width:${W.p * 100}%"></i></div></div><div class="ft"><span>Your own project stays as it is</span><span style="flex:1"></span><button class="sbt" data-act="shclose">Cancel</button></div>`; }
  return `${head}<div class="bd"><div class="big">${shName} is ready</div><p>Moody opened the copy without your files: ${W.lost ? 'one file is missing, the rest is in it' : 'everything the song plays is in it'}. ${shSize(W)} MB, in ~/Desktop.</p>
      ${W.lost ? '<div class="ln"><span class="box fix bad">!</span><div class="n"><span class="bad">Vocal verse 2.wav</span> <small>on Vocal, bars 11 to 14: silent</small></div></div>' : ''}
      <h6>${W.print ? 'To hear the song they need only Moody. To change these sounds they need' : 'To hear these tracks as you do they need'}</h6>${plugs}
      <p style="margin-top:8px">This list is in the file too, as <i>Read me.txt</i>.</p></div>
    <div class="ft"><button class="sbt" data-act="toast" data-v="Copies the list, to paste in a message">Copy the list</button><span style="flex:1"></span><button class="sbt" data-act="toast" data-v="Shows the file in the Finder">Reveal</button><button class="sbt on" data-act="shclose">Done</button></div>`;
}
function shDraw() {
  win.querySelectorAll('.shw, .shscrim').forEach(el => el.remove()); if (!SH.w) return;
  const sc = document.createElement('div'); sc.className = 'scrim shscrim'; win.appendChild(sc);
  const d = document.createElement('div'); d.className = 'abw shw'; d.dataset.zone = 'sharing'; d.innerHTML = shHTML(); win.appendChild(d);
}
const shOpen = o => { SH.w = { step: 'ask', p: 0, spare: false, print: true, lost: false, ...o }; };

// ---------- the other side: tracks that play their print ----------
const shMode = tid => SH.other && shPlug(tid) ? SH.mode[tid] || (SH.has ? 'live' : 'print') : null;
const headerHTMLSh = headerHTML;
headerHTML = (t, h, top, preview) => { // eslint-disable-line no-func-assign
  const html = headerHTMLSh(t, h, top, preview), m = shMode(t.id); if (!m) return html;
  const p = shPlug(t.id).n, old = SH.old[t.id];
  const says = m === 'live' ? (SH.has ? `${p} plays. Its printed audio is here too` : `Live, without ${p}`) : old ? `Printed audio from before your change: it does not have it` : `Plays its printed audio${SH.has ? '' : `: ${p} is not installed`}`;
  return html.replace('<span class="nm">', `<button class="tq prt ${m === 'print' ? old ? 'old' : 'on' : 'off'}" data-act="shprt" data-t="${t.id}" ${tip(`${says} — click to choose`, '', 'track.printed')}>${ic('printed')}</button><span class="nm">`);
};
Object.assign(ACT2, {
  shopen: () => { closeFloats(); shOpen({}); render(); }, shclose: () => { clearTimeout(SH.timer); SH.w = null; render(); },
  shtick: v => { SH.w[v] = !SH.w[v]; render(); }, shfind: () => { SH.w.lost = false; S.msg = 'Found Vocal verse 2.wav and relinked it'; render(); },
  shgo: () => { SH.w.step = 'run'; SH.w.p = 0; render(); const t0 = performance.now(); const step = () => { if (!SH.w || SH.w.step !== 'run') return; SH.w.p = Math.min(1, (performance.now() - t0) / 4200); if (SH.w.p >= 1) SH.w.step = 'done'; shDraw(); if (SH.w.p < 1) SH.timer = setTimeout(step, 90); }; step(); },
  shprt: (v, tid, el) => { const m = shMode(tid), p = shPlug(tid).n, wr = win.getBoundingClientRect(), r = el.getBoundingClientRect(), k = wr.width / win.offsetWidth || 1;
    menu((r.left - wr.left) / k, (r.bottom - wr.top) / k + 3, [{ h: `${byId(tid).name} plays` }, { n: SH.has ? `Live, through ${p}` : `Live, without ${p}`, k: m === 'live' ? '✓' : '', act: 'shset', v: 'live', t: tid }, { n: 'Its printed audio', k: m === 'print' ? '✓' : SH.old[tid] ? 'from before your change' : '', act: 'shset', v: 'print', t: tid },
      '-', ...(SH.has ? [{ n: 'Print it again', act: 'shagain', t: tid }] : []), { n: 'Remove the printed audio', act: 'toast', v: 'Removes it: one undo step' }]); },
  shset: (v, tid) => { closeFloats(); SH.mode[tid] = v; S.msg = v === 'print' ? `${byId(tid).name} plays its printed audio; its notes and plug-in stay` : SH.has ? `${byId(tid).name} plays live` : `${byId(tid).name} plays live, without ${shPlug(tid).n}`; render(); },
  shagain: (v, tid) => { closeFloats(); delete SH.old[tid]; S.msg = `Printed ${byId(tid).name} again`; render(); },
});
{
  const over = drawOverlays; drawOverlays = () => { over(); shDraw(); }; // eslint-disable-line no-func-assign
  const resetWas = resetExtras; resetExtras = () => { resetWas(); clearTimeout(SH.timer); if (SH.arm) T.forEach((t, i) => { t.arm = SH.arm[i]; }); Object.assign(SH, { w: null, other: false, has: false, mode: {}, old: {}, arm: null }); }; // eslint-disable-line no-func-assign
}
CMDS.push({ n: 'Prepare for sharing…', id: 'project.share', k: '', alias: 'send, bandmate, zip, archive, collaborate, pack, export project', f: () => ACT2.shopen() });

const shOther = has => { calm(); S.playing = S.recording = false; S.lower = false; S.pos = 8; SH.arm = T.map(t => t.arm); T.forEach(t => { t.arm = false; }); SH.other = true; SH.has = has; };
Object.assign(DEMOS, {
  share: () => { calm(); S.lower = false; shOpen({}); S.msg = ''; },
  sharelost: () => { calm(); S.lower = false; shOpen({ lost: true }); },
  sharedone: () => { calm(); S.lower = false; shOpen({ step: 'done', p: 1 }); },
  shareother: () => { shOther(false); S.msg = '4 tracks play printed audio: EZdrummer 3, Helix Native and Surge XT are not installed'; },
  shareback: () => { shOther(true); SH.old = { drums: true }; SH.mode = { drums: 'print' }; S.sel = new Set(['drums']); S.msg = 'With the plug-ins here every track plays live; the drums were set to their print, which is older than the last change'; setTimeout(() => { const b = win.querySelector('.hdr[data-t="drums"] .prt'); if (b && SH.other) ACT2.shprt('', 'drums', b); }, 40); },
});
