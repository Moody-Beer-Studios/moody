// The mock of the window, 36: new versions of Moody (proposal, #updates). At the first start one question:
// keep Moody up to date? When yes, Moody asks GitHub once a day, downloads a new version in the background, checks
// its signature, and puts it in place at the next restart. An icon in the status line says one is ready.
// After the update, What's changed opens once, from the CHANGELOG.md inside the app. Settings gains Updates.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.upask { position: absolute; z-index: 40; right: 14px; bottom: 38px; width: 352px; box-sizing: border-box; padding: 14px 16px 12px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); font-size: 12px; color: var(--dim); }
.upask b { display: block; font: 600 13px var(--f-ui); color: var(--text); margin-bottom: 6px; }
.upask p { margin: 0 0 8px; line-height: 1.45; }
.upask .upbtns, .uppop .upbtns { display: flex; gap: 6px; justify-content: flex-end; margin-top: 10px; }
.upask .upbtns .sbt { height: 24px; font-size: 11.5px; }
.upask small { display: block; color: var(--faint); font-size: 11px; }
.status .pc.upc { position: relative; padding: 0 5px; color: var(--accent); }
.status .pc.upc.out { color: var(--dim); }
.status .pc.upc i { position: absolute; right: 2px; top: 2px; width: 5px; height: 5px; border-radius: 50%; background: var(--accent); }
.status .pc.upc.out i { display: none; }
.uppop { position: absolute; z-index: 40; width: 300px; box-sizing: border-box; padding: 12px 14px 10px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); font-size: 12px; color: var(--dim); }
.uppop b { display: block; font: 600 13px var(--f-ui); color: var(--text); margin-bottom: 4px; }
.uppop p { margin: 0; line-height: 1.45; }
.uppop .upbtns { display: flex; gap: 6px; justify-content: flex-end; align-items: center; margin-top: 10px; }
.uppop .upbtns .sbt { height: 24px; font-size: 11.5px; }
.uppop .upbtns .skip { margin-right: auto; font-size: 11px; color: var(--faint); cursor: default; }
.uppop .upbtns .skip:hover { color: var(--text); }
.upw { width: 600px; height: auto; max-height: 560px; }
.upw .ahd .t { width: auto; }
.upw .up-body { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: thin; padding: 6px 22px 16px; }
.up-ver { padding: 12px 0 4px; border-bottom: 1px solid var(--line); }
.up-ver:last-child { border-bottom: 0; }
.up-ver h3 { margin: 0 0 2px; display: flex; align-items: baseline; gap: 8px; font: 600 13px var(--f-ui); color: var(--text); }
.up-ver h3 small { font: 400 11px var(--f-ui); color: var(--faint); }
.up-ver p { margin: 4px 0 6px; font-size: 12px; line-height: 1.5; color: var(--dim); }
.up-ver h4 { margin: 8px 0 2px; font: 500 11px var(--f-ui); color: var(--faint); text-transform: uppercase; letter-spacing: .04em; }
.up-ver ul { margin: 0 0 6px; padding-left: 16px; font-size: 12px; line-height: 1.5; color: var(--text); }
.up-ver a { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
.up-ver figure { margin: 6px 0 10px; }
.up-ver figure svg { display: block; width: 100%; height: auto; border-radius: 6px; box-shadow: 0 0 0 1px var(--line); }
.up-ver figcaption { margin-top: 4px; font-size: 11px; color: var(--faint); }
.upw .abf { gap: 6px; }
.abw .ab-notes { margin: 8px 6px 6px; border-bottom: 1px solid var(--line); border-radius: 5px 5px 0 0; height: 40px; }
.abw .ab-notes .l { color: var(--faint); }
.abw .ab-filter { padding: 4px 12px 0; }
.abw .ab-filter input { all: unset; display: block; width: 100%; height: 26px; box-sizing: border-box; padding: 0 8px; border-radius: 5px; background: var(--groove); box-shadow: inset 0 0 0 1px var(--line); font: 12px var(--f-ui); color: var(--text); caret-color: var(--accent); }
.abw .ab-filter input::placeholder { color: var(--faint); }
.abw .ab-pane .ab-notespane { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: thin; padding: 6px 22px 16px; }
.setw .up-this { margin: -4px 0 10px; font-size: 12px; color: var(--dim); }
.setw .up-this b { display: block; font: 500 13px var(--f-ui); color: var(--text); margin-bottom: 2px; }
.upw .abf .sbt { height: 20px; font-size: 11px; }
</style>`);

const UP_NOW = '0.1.0-alpha.1', UP_NEXT = '0.1.0-alpha.2';
// What CHANGELOG.md would hold: one section a version, newest first, written by hand at each release
const UP_LOG = [
  [UP_NEXT, '8 January 2027', 'A quieter month: mostly things testers ran into.', [
    ['New', ['The Piano has a soft pedal you can automate: its row is under the sustain’s. [How the pedals work](docs/piano)', '![The soft pedal’s row, under the sustain’s](softpedal)', 'Help → What’s changed, which you are reading.']],
    ['Better', ['Take lanes open where the last take was recorded, not at the top.', 'Rendering a long song uses all the cores on Windows too.']],
    ['Fixed', ['A fade dragged past the item’s middle could flip the item’s gain ([issue 14](issues/14)).', 'Opening a REAPER project with an empty folder track stopped the import.']]]],
  [UP_NOW, '20 December 2026', 'The first public alpha. Moody is the DAW I made for myself and my bands; it may be of use to you.', []],
];

// A picture in the notes: a PNG beside CHANGELOG.md, rendered by the rig; drawn here as an SVG
const UP_PICS = {
  softpedal: () => { const W = 556, H = 120, row = (y, name, pts, c) => `<rect x="0" y="${y}" width="${W}" height="48" fill="var(--bg)"/><text x="10" y="${y + 18}" font-size="11" fill="var(--text)" font-family="Inter">${name}</text>
    <polyline points="${pts.map(([x, v]) => `${130 + x * 4.2},${y + 42 - v * 34}`).join(' ')}" fill="none" stroke="${c}" stroke-width="1.6"/>${pts.map(([x, v]) => `<circle cx="${130 + x * 4.2}" cy="${y + 42 - v * 34}" r="2.6" fill="${c}"/>`).join('')}`;
    return `<svg viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg"><rect width="${W}" height="${H}" fill="var(--panel)"/>${row(8, 'Sustain', [[0, 0], [10, 0], [10, 1], [40, 1], [40, 0], [52, 0], [52, 1], [100, 1]], 'var(--accent)')}${row(62, 'Soft pedal', [[0, 0], [24, 0], [24, 1], [70, 1], [70, 0], [100, 0]], '#7a8fd6')}<line x1="120" y1="0" x2="120" y2="${H}" stroke="var(--line)"/></svg>`; },
};
// The notes are Markdown with links and pictures: [words](url) opens the browser, ![caption](name) is a picture
const upMd = t => { const pic = t.match(/^!\[(.*)\]\((.*)\)$/); if (pic) return `<figure>${UP_PICS[pic[2]]()}<figcaption>${esc(pic[1])}</figcaption></figure>`;
  return esc(t).replace(/\[([^\]]+)\]\(([^)]+)\)/g, (m, w, u) => `<a data-act="toast" data-v="Opens moody-beer-studios.github.io/${u} in the browser">${w}</a>`); };
const up0 = () => ({ ahead: false, pop: false, ask: false, ready: false, out: false, news: null, setting: 'day', how: 'restart' });
S.up = up0();

function upAskHTML() {
  return `<b>New versions of Moody</b>
    <p>Moody can look for a new version once a day and put it in place for you, the next time you start it.</p>
    <p>It asks GitHub which version is the latest. Nothing about you or your projects is sent.</p>
    <small>Settings → Updates can change this later.</small>
    <div class="upbtns">${sbt('Not now', false, 'upask', 'no')}${sbt('Keep Moody up to date', true, 'upask', 'yes')}</div>`;
}
// The sign: an icon in the status line, no words, with a dot while a version waits. Its click opens a small card
// over it: what is ready, What's new, Restart now. Out (this copy can't replace itself): the icon dims, no dot.
IC.update = '<path d="M8 2.5v7.5M5 7l3 3 3-3"/><path d="M3 11.5v2h10v-2"/>';
function upChip() {
  const U = S.up; if (!U.ready && !U.out) return '';
  const t = U.out ? `Moody ${UP_NEXT} is out` : `Moody ${UP_NEXT} is ready`;
  return `<button class="pc upc ${U.out ? 'out' : ''}" data-act="upmenu" ${tip(t)}>${ic('update', 's14')}<i></i></button>`;
}
function upPopHTML() {
  return S.up.out
    ? `<b>Moody ${UP_NEXT} is out</b><p>This copy runs from the disk image, so it can’t replace itself. Drag Moody to Applications and later versions install by themselves.</p>
      <div class="upbtns"><span class="skip" data-act="upskip">Skip this version</span>${sbt('What’s new', false, 'upnews')}${sbt('Download…', true, 'toast', 'Opens the release on the website: the .dmg for this Mac')}</div>`
    : `<b>Moody ${UP_NEXT} is ready</b><p>Downloaded and checked. It installs when Moody restarts; your project opens again where you left it.</p>
      <div class="upbtns"><span class="skip" data-act="upskip">Skip this version</span>${sbt('What’s new', false, 'upnews')}${sbt('Restart now', true, 'uprestart')}</div>`;
}
const renderStatusUp = renderStatus;
renderStatus = () => renderStatusUp().replace(/(<span class="msg[^>]*>[\s\S]*?<\/span>)/, m => m + upChip()); // eslint-disable-line no-func-assign

const upVersions = vs => vs.map(([v, date, line, parts]) => `<div class="up-ver"><h3>${esc(v)}<small>${esc(date)}</small></h3>${line ? `<p>${esc(line)}</p>` : ''}
  ${parts.map(([h, items]) => `<h4>${h}</h4><ul>${items.map(i => i.startsWith('![') ? upMd(i) : `<li>${upMd(i)}</li>`).join('')}</ul>`).join('')}</div>`).join('');
function upNewsHTML() {
  const vs = UP_LOG.filter(v => S.up.news.includes(v[0]));
  return `<div class="ahd"><div class="t">What’s changed<span class="mono">${S.up.news.length > 1 ? `${UP_NOW} → ${UP_NEXT}` : esc(S.up.news[0])}</span></div></div>
    <div class="up-body">${upVersions(vs)}</div>
    <div class="abf">${S.up.ahead
      ? `<span>Not installed yet: Moody ${UP_NOW} is running</span><span style="flex:1"></span>${sbt('Later', false, 'upclose')}${S.up.out ? sbt('Download…', true, 'toast', 'Opens the release on the website: the .dmg for this Mac') : sbt('Restart and install', true, 'uprestart')}`
      : `<span>Help → What’s changed shows this again · every version’s notes are on the website</span><span style="flex:1"></span>${sbt('Close', true, 'upclose')}`}</div>`;
}
function drawUpdates() {
  win.querySelectorAll('.upask, .upw, .upscrim, .uppop').forEach(el => el.remove());
  const U = S.up;
  const chip = win.querySelector('.upc');
  if (U.pop && chip) { const wr = win.getBoundingClientRect(), r = chip.getBoundingClientRect(), d = document.createElement('div'); d.className = 'uppop'; d.dataset.zone = 'updates';
    d.innerHTML = upPopHTML(); d.style.left = Math.max(8, r.left - wr.left - 150) + 'px'; d.style.bottom = (wr.bottom - r.top + 6) + 'px'; win.appendChild(d); }
  if (U.ask) { const d = document.createElement('div'); d.className = 'upask'; d.dataset.zone = 'updates'; d.innerHTML = upAskHTML(); win.appendChild(d); }
  if (U.news) {
    const sc = document.createElement('div'); sc.className = 'scrim upscrim'; sc.dataset.act = 'upclose'; win.appendChild(sc);
    const d = document.createElement('div'); d.className = 'abw upw'; d.dataset.zone = 'updates'; d.innerHTML = upNewsHTML(); win.appendChild(d);
  }
}
const drawOverlaysUp = drawOverlays;
drawOverlays = () => { drawOverlaysUp(); drawUpdates(); }; // eslint-disable-line no-func-assign
const resetExtrasUp = resetExtras;
resetExtras = () => { resetExtrasUp(); S.up = up0(); }; // eslint-disable-line no-func-assign

// Settings gains Updates, last but Keys and Project (they are not the machine's)
PLACES.Updates = ['Yours, on this computer: kept in settings.toml', [
  ['Look for new versions', 'Once a day, at start and while Moody runs. One question to GitHub; nothing about you is sent', ['Once a day', 'Never'], 0],
  ['Install updates', 'Each is downloaded in the background and checked against Moody’s signature first', ['When Moody restarts', 'Only when I say'], 0],
  ['After an update', 'Show what changed in it, once, at the first start. Help → What’s changed has it either way', ['Show what’s changed', 'Don’t show'], 0],
  ['Last looked', `Today at 09:12: ${UP_NEXT} is the latest, downloaded and ready`, ['Look now'], -1],
]];
// What runs, at the top: plain text, not a field; where it is only when that stops it installing updates
const drawSettingsUp = drawSettings;
drawSettings = () => { drawSettingsUp(); if (S.settings !== 'Updates') return; // eslint-disable-line no-func-assign
  win.querySelector('.setw .main .hd').insertAdjacentHTML('afterend', `<div class="up-this"><b>Moody ${UP_NOW}</b>${S.up.out ? 'Moody is running from the disk image, so it can’t install updates itself. Drag it to Applications and they install by themselves again.' : ''}</div>`); };
// The places with a setting or two of their own, and the order of them all
Object.assign(PLACES, {
  Trackpad: ['Yours, in every project: kept in settings.toml', [['Listen to a hit', 'Milliseconds a finger on the trackpad’s drums is listened to before it sounds: shorter sounds sooner, longer hears better how hard it landed', '12'], ['Hold the pointer still', 'While the trackpad plays drums the pointer stays where it was', ['On', 'Off'], 0]]],
  Comments: ['Yours, in every project: kept in settings.toml', [['Your name', 'The name your comments carry, on this computer; empty is the account’s name', '']]],
  Reports: ['Yours, in every project: kept in settings.toml', [['Crash reports', 'After a crash: ask whether to send its report to Moody’s makers, send it without asking, or never keep one', ['Ask', 'Send', 'Never'], 0]]],
});
['Trackpad', 'Plug-ins', 'Files', 'Comments', 'Reports', 'Updates', 'Assistant', 'Audio', 'MIDI', 'Keys', 'Project'].forEach(k => { const v = PLACES[k]; delete PLACES[k]; PLACES[k] = v; });

function upRestart() { // what the restart looks like: the same project, the sign gone, What's changed on top
  S.up.ready = false; S.up.pop = false; S.up.ahead = false; S.up.news = [UP_NEXT]; S.msg = `Updated to ${UP_NEXT}. Idea 2026-11-17 21.06.10 is open where you left it`; closeFloats(); render();
}
const fillAboutUp = fillAbout;
fillAbout = () => { fillAboutUp(); const A = S.about, d = win.querySelector('.abw'); if (!A || !d) return; // eslint-disable-line no-func-assign
  const col = d.querySelector('.ab-col'); col.querySelector('.ab-notes')?.remove();
  col.insertAdjacentHTML('afterbegin', `<div class="ab-row ab-notes ${A.notes ? 'on' : ''}" data-act="upaboutnotes"><span class="n">What’s changed</span><span class="l">every version’s notes</span></div>`);
  if (A.notes) { d.querySelectorAll('.ab-rows .ab-row.on').forEach(r => r.classList.remove('on')); d.querySelector('.ab-pane').innerHTML = `<div class="ab-notespane">${upVersions(UP_LOG.slice(S.up.updated ? 0 : 1))}</div>`; } };
const drawAboutUp = drawAbout;
// the filter sits over the components it filters, in the left column (Beer, 2026-12-18)
drawAbout = () => { drawAboutUp(); const d = win.querySelector('.abw'); if (!d) return; // eslint-disable-line no-func-assign
  d.querySelector('.ahd .mono').textContent = S.up.updated ? UP_NEXT : UP_NOW;
  const q = d.querySelector('#abq'), f = document.createElement('div'); f.className = 'ab-filter'; f.appendChild(q); q.placeholder = 'Filter by name or licence';
  d.querySelector('.ab-count').before(f); q.focus({ preventScroll: true }); };
Object.assign(ACT2, {
  upaboutnotes: () => { S.about.notes = true; fillAbout(); },
  aboutpick: v => { S.about.notes = false; S.about.i = +v; fillAbout(); },
  upask: v => { S.up.ask = false; S.msg = v === 'yes' ? 'Moody will look for new versions once a day' : 'Moody won’t look for new versions. Settings → Updates can turn it on'; render(); focusWin(); },
  upclose: () => { S.up.news = null; S.up.ahead = false; render(); focusWin(); },
  upmenu: () => { S.up.pop = !S.up.pop; drawUpdates(); },
  uprestart: () => upRestart(),
  upnews: () => { closeFloats(); S.up.pop = false; S.up.ahead = true; S.up.news = [UP_NEXT]; render(); },
  upskip: () => { closeFloats(); S.up.pop = false; S.up.ready = S.up.out = false; S.msg = `Skipped ${UP_NEXT}. The next version will be offered again`; render(); },
});
// a press beside the card, or Esc, folds it away
win.addEventListener('pointerdown', e => { if (S.up?.pop && !e.target.closest('.uppop, .upc')) { S.up.pop = false; drawUpdates(); } }, true);
win.addEventListener('keydown', e => {
  if (S.up?.pop && e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); S.up.pop = false; return drawUpdates(); }
  if (!S.up?.news) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); ACT2.upclose(); }
  else if (e.key === 'Enter' && !e.metaKey) { e.preventDefault(); e.stopImmediatePropagation(); if (S.up.ahead && S.up.ready) upRestart(); else ACT2.upclose(); }
}, true);
CMDS.push(
  { n: 'What’s changed', id: 'updates.news', k: '', alias: 'release notes, changelog, new, version', f: () => { S.settings = null; S.about = null; S.up.news = [UP_NOW]; render(); } },
  { n: 'Look for a new version', id: 'updates.check', k: '', alias: 'update, upgrade, latest', act: 'toast', v: `Moody ${UP_NOW} is the latest` },
);
Object.assign(DEMOS, {
  upask: () => { calm(); S.up.ask = true; S.msg = ''; },
  upready: () => { calm(); S.up.ready = true; S.msg = `Moody ${UP_NEXT} is ready: it installs when you restart`; },
  upreadyopen: () => { calm(); S.up.ready = true; S.up.pop = true; },
  upsetout: () => { calm(); S.up.out = true; S.settings = 'Updates'; },
  upabout: () => { calm(); S.up.updated = true; S.about = { q: '', i: 0, notes: true }; },
  upahead: () => { calm(); S.up.ready = true; S.up.ahead = true; S.up.news = [UP_NEXT]; },
  upnews: () => { calm(); S.up.news = [UP_NEXT]; S.msg = `Updated to ${UP_NEXT}. Idea 2026-11-17 21.06.10 is open where you left it`; },
  upsettings: () => { calm(); S.up.ready = true; S.settings = 'Updates'; },
  upout: () => { calm(); S.up.out = true; S.up.pop = true; },
});
