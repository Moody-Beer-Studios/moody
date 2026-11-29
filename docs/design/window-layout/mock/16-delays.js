// The mock of the window, 16 of 16: the delays proposed in #delays: their rows, their pictures, two states to jump to.
'use strict';

// Each row: name, value as shown, where its bar stands (0 to 1). The Delay's own rows, with the three it gains, are
// shown only where a slot says `more` (the as-built Delay elsewhere keeps its seven).
const DELAY_MORE = [['Note', '1/8 D', .5], ['Time', '281 ms', .45], ['Right', '1/4', .6], ['Feedback', '45 %', .45], ['Mix', '25 %', .25], ['Mode', 'Stereo', 0], ['Low cut', '150 Hz', .15], ['High cut', '6.00 kHz', .78], ['Duck', '60 %', .6], ['Diffuse', '30 %', .3]];
const DELAY_ROWS = {
  'Tape echo': [['Note', '1/4', .6], ['Time', '500 ms', .5], ['Heads', '1 + 3', .5], ['Feedback', '105 %', .875], ['Wow', '30 %', .3], ['Flutter', '20 %', .2], ['Drive', '40 %', .4], ['Age', '50 %', .5], ['Character', 'Tape', 0], ['Mix', '35 %', .35]],
  'Pitch delay': [['Note', '1/8', .45], ['Time', '250 ms', .3], ['Pitch', '+7 st', .7], ['Feedback', '55 %', .55], ['Mode', 'Ping-pong', .5], ['Low cut', '200 Hz', .2], ['High cut', '8.00 kHz', .37], ['Mix', '30 %', .3]],
  'Reverse delay': [['Note', '1/4', .6], ['Time', '500 ms', .5], ['Feedback', '40 %', .4], ['Smooth', '25 %', .25], ['Mode', 'Stereo', 0], ['Low cut', 'Off', 0], ['High cut', '9.00 kHz', .42], ['Mix', '40 %', .4]],
  'Multi-tap': [['Grid', '1/16', .3], ['Steps', '16', 1], ['Feedback', '30 %', .3], ['Spread', '80 %', .8], ['Tone', '−30 %', .35], ['Swing', '0 %', 0], ['Low cut', '100 Hz', .1], ['High cut', '7.00 kHz', .3], ['Mix', '35 %', .35]],
  'Granular delay': [['Note', '1/8 D', .5], ['Time', '375 ms', .4], ['Grain', '60 ms', .3], ['Scatter', '40 %', .4], ['Pitch', '±12 st', .5], ['Reverse', '25 %', .25], ['Feedback', '50 %', .5], ['Mix', '40 %', .4]],
  Stutter: [['Hold', 'Off', 0], ['Note', '1/16', .3], ['Gate', '80 %', .8], ['Fall', '0 st', 0], ['Fade', '10 %', .1], ['Mix', '100 %', 1]],
};
const DELAYS = Object.keys(DELAY_ROWS);
Object.assign(BUILTIN_PARAMS, DELAY_ROWS);
Object.assign(REVERB_ROWS, DELAY_ROWS); // drawn the same way: a row per value, the switch in the accent when on
REVERBS.push(...DELAYS); // and 220 wide, as the reverbs

const axis = (W, H, left, right) => `<text class="gt" x="8" y="${H - 3}">${left}</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">${right}</text>`;
const corner = (W, txt, hot) => `<text class="gt" x="${W - 6}" y="12" text-anchor="end" style="${hot ? 'fill:var(--accent)' : ''}">${txt}</text>`;
// The Delay, with more: what is played (grey) and the repeats under it, ducked while it plays and back up in the gaps; the
// right side's own time below the line; with diffuse each repeat a little wider than the last.
function delayMorePicture(W, H) {
  const mid = H / 2 - 4, span = 2400, x = t => 8 + t / span * (W - 16), bot = H - 14;
  const played = `<path d="M${x(0)} ${mid} L${x(0)} ${mid - 30} L${x(900)} ${mid - 26} L${x(960)} ${mid} Z" fill="var(--faint)" opacity=".5"/><text class="gt" x="${x(380)}" y="${mid - 16}">played</text>`;
  const duck = t => t < 1000 ? .35 : Math.min(1, .35 + (t - 1000) / 250 * .65);
  const side = (ms, up, fb) => [0, 1, 2, 3, 4, 5, 6, 7].map(k => { const t = ms * (k + 1); if (t > span) return '';
    const h = Math.max(1.5, (mid - 10) * fb ** (k / 2) * duck(t)), w = 3 + k * 1.2;
    return `<rect x="${(x(t) - w / 2).toFixed(1)}" y="${(up ? mid - h : mid).toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="1.5" fill="var(--accent)" opacity="${(t < 1000 ? .45 : .95 - k * .07).toFixed(2)}"/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="0" x2="${W}" y1="${mid}" y2="${mid}"/>${played}${side(281, true, .45)}${side(500, false, .45)}
    <line class="gl" x1="${x(960)}" x2="${x(960)}" y1="4" y2="${bot}" stroke-dasharray="2 3"/><text class="gt" x="${x(960) + 3}" y="${bot - 2}">ducked till here</text>
    <text class="gt" x="4" y="12">L ↑ R ↓</text>${corner(W, '1/8 D · 1/4')}${axis(W, H, '0', '2.4 s')}</svg>`;
}
// Tape: each repeat from the heads chosen, warmer and smeared a little more each pass, the time wobbling (the line on top);
// feedback past 100 % grows until the tape holds it.
function tapePicture(W, H, f) {
  const mid = H - 16, span = 3000, x = t => 8 + t / span * (W - 16), run = f.runaway;
  let wob = ''; for (let i = 0; i <= 60; i++) { const xx = 8 + i / 60 * (W - 16); wob += (i ? 'L' : 'M') + xx.toFixed(1) + ' ' + (24 + 2.2 * Math.sin(i * .5) + 1.2 * Math.sin(i * 2.3)).toFixed(1); }
  const heads = [500 / 3, 500], bars = [];
  for (let k = 0; k < 14; k++) for (const [j, hd] of heads.entries()) { const t = hd + k * 500; if (t > span) continue;
    const a = run ? Math.min(1, .55 * 1.05 ** k) : .55 * .6 ** k * (j ? 1 : .7), h = Math.max(1.5, (mid - 34) * a), w = 3 + k * .9;
    bars.push(`<rect x="${(x(t) - w / 2).toFixed(1)}" y="${(mid - h).toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="1.5" fill="var(--accent)" opacity="${Math.max(.3, .95 - k * .05).toFixed(2)}"/>`); }
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="${wob}" fill="none" stroke="var(--dim)" stroke-width="1"/><text class="gt" x="8" y="14">wow</text><text class="gt" x="8" y="${H - 3}">0</text>
    <line class="gl" x1="0" x2="${W}" y1="${mid}" y2="${mid}"/><rect x="${x(0) - 2}" y="34" width="4" height="${mid - 34}" rx="1" fill="var(--text)" opacity=".5"/>${bars.join('')}
    ${corner(W, run ? 'Runaway · 105 %' : 'heads 1 + 3 · 60 %', run)}<text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">3 s</text></svg>`;
}
// Each repeat a step further in pitch: up the picture, later and fainter
function pitchPicture(W, H) {
  const bot = H - 14, x = t => 30 + t / 1500 * (W - 38), rows = ['0', '+7', '+14', '+21'], y = k => bot - 6 - k * ((bot - 30) / 3);
  const grid = rows.map((n, k) => `<line class="gl" x1="26" x2="${W - 6}" y1="${y(k)}" y2="${y(k)}" stroke-dasharray="2 3"/><text class="gt" x="4" y="${y(k) + 3}">${n}</text>`).join('');
  const taps = [0, 1, 2, 3].map(k => `<rect x="${x(k * 250) - 2}" y="${y(k) - 5}" width="${k ? 18 : 22}" height="10" rx="3" fill="var(--accent)" opacity="${(1 - k * .17).toFixed(2)}"/>`).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${grid}${taps}${corner(W, '+7 st · 55 %')}${axis(W, H, '', '1.5 s')}</svg>`;
}
// Each slice of what was played, backwards a slice later: it swells to the end, then repeats fainter
function reverseDelayPicture(W, H) {
  const bot = H - 14, x = b => 8 + b / 4 * (W - 16);
  const slice = (b, a, op) => `<path d="M${x(b)} ${bot} C${x(b + .55)} ${bot - 2} ${x(b + .85)} ${bot - a * .5} ${x(b + 1)} ${bot - a} L${x(b + 1)} ${bot} Z" fill="color-mix(in srgb, var(--accent) 25%, transparent)" stroke="var(--accent)" opacity="${op}"/>`;
  const played = `<path d="M${x(0)} ${bot} L${x(0)} ${bot - 52} C${x(.4)} ${bot - 30} ${x(.8)} ${bot - 12} ${x(1)} ${bot - 6} L${x(1)} ${bot} Z" fill="var(--faint)" opacity=".55"/>`;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${bot}" y2="${bot}"/>${played}${slice(1, 52, 1)}${slice(2, 21, .75)}${slice(3, 8, .5)}
    ${[1, 2, 3].map(b => `<line class="gl" x1="${x(b)}" x2="${x(b)}" y1="16" y2="${bot}" stroke-dasharray="2 3"/>`).join('')}<text class="gt" x="${x(0) + 2}" y="${bot - 56}">played</text>
    ${corner(W, '1/4 · 500 ms')}${axis(W, H, '', '1 bar')}</svg>`;
}
// The pattern: sixteen steps of the grid, a tap where a bar stands, as loud as it is tall; left taps up, right down
const TAPS = [[0, .9, 0], [3, .6, -1], [6, .7, 1], [8, .45, 0], [10, .5, -1], [11, .3, 1], [14, .55, -1]];
function multiTapPicture(W, H) {
  const bot = H - 14, mid = (bot + 18) / 2, step = (W - 16) / 16, x = s => 8 + s * step;
  const cells = Array.from({ length: 16 }, (_, s) => `<rect x="${x(s) + 1}" y="18" width="${step - 2}" height="${bot - 18}" rx="2" fill="${s % 4 ? 'transparent' : 'color-mix(in srgb, var(--faint) 14%, transparent)'}" stroke="var(--line)"/>`).join('');
  const taps = TAPS.map(([s, a, p]) => { const h = a * (mid - 10), y0 = p < 0 ? mid - h : p > 0 ? mid : mid - h / 2;
    return `<rect class="h" data-drag="param" x="${x(s) + 3}" y="${y0.toFixed(1)}" width="${step - 6}" height="${h.toFixed(1)}" rx="1.5" fill="var(--accent)" ${tip('A tap — drag up or down for its level; click an empty step for a new one, a tap to take it away', '', 'fx.set_params')}/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${cells}<line class="gl" x1="8" x2="${W - 8}" y1="${mid}" y2="${mid}" stroke-dasharray="2 3"/>${taps}
    <text class="gt" x="8" y="${H - 3}">1</text><text class="gt" x="${x(4) + 2}" y="${H - 3}">2</text><text class="gt" x="${x(8) + 2}" y="${H - 3}">3</text><text class="gt" x="${x(12) + 2}" y="${H - 3}">4</text>
    ${corner(W, '7 taps · 1/16')}<text class="gt" x="4" y="12">L ↑ R ↓</text></svg>`;
}
// The grains sounding now: across, how far back in the line each was taken (around the time, as far as the scatter);
// up, how far it was moved in pitch; hollow, one played backwards
function granularPicture(W, H) {
  const bot = H - 14, r = rng(9), x = ms => 8 + ms / 1500 * (W - 16), y = st => (bot + 18) / 2 - st / 12 * ((bot - 26) / 2);
  const centres = [375, 750, 1125, 1500], band = centres.map(c => `<rect x="${x(c - 90)}" y="18" width="${x(c + 90) - x(c - 90)}" height="${bot - 18}" fill="color-mix(in srgb, var(--faint) 25%, transparent)"/>`).join('');
  const dots = Array.from({ length: 40 }, () => { const k = Math.floor(r() * 4), ms = centres[k] + (r() - .5) * 180, st = r() > .55 ? 0 : r() > .5 ? 12 : -12, back = r() < .25, o = (.95 - k * .18).toFixed(2), rr = (1.6 + r() * 2.2).toFixed(1);
    return `<circle cx="${x(ms).toFixed(1)}" cy="${(y(st) + (r() - .5) * 3).toFixed(1)}" r="${rr}" fill="${back ? 'none' : 'var(--accent)'}" stroke="var(--accent)" opacity="${o}"/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${band}<line class="gl" x1="8" x2="${W - 8}" y1="${y(0)}" y2="${y(0)}" stroke-dasharray="2 3"/>${dots}
    <text class="gt" x="4" y="${y(12) + 3}">+12</text><text class="gt" x="4" y="${y(-12) + 3}">−12</text>${corner(W, '1/8 D · 60 ms grains')}${axis(W, H, 'now', '1.5 s ago')}</svg>`;
}
// Held: the slice caught at the note, repeated, each a gate's length of the step; with a fall, each a little lower
function stutterPicture(W, H, f) {
  const bot = H - 14, step = (W - 16) / 8, x = k => 8 + k * step, held = f.held;
  const played = `<path d="M8 ${bot} ${Array.from({ length: 40 }, (_, i) => `L${(8 + i / 39 * (W - 16)).toFixed(1)} ${(bot - 10 - 16 * Math.abs(Math.sin(i * .9)) * (i % 5 ? .6 : 1)).toFixed(1)}`).join(' ')} L${W - 8} ${bot} Z" fill="var(--faint)" opacity="${held ? .25 : .55}"/>`;
  const reps = held ? Array.from({ length: 8 }, (_, k) => `<rect x="${x(k) + 1}" y="${bot - 46}" width="${(step * .8 - 2).toFixed(1)}" height="46" rx="2" fill="color-mix(in srgb, var(--accent) 28%, transparent)" stroke="var(--accent)" opacity="${(1 - k * .06).toFixed(2)}"/>`).join('') : '';
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${bot}" y2="${bot}"/>${played}${reps}
    ${corner(W, held ? 'Held · 1/16 · 80 %' : 'Hold off: passes the sound', held)}${axis(W, H, '', '1/2 bar')}</svg>`;
}
Object.assign(REVERB_PICS, {
  'Tape echo': (W, H, f) => tapePicture(W, H, f),
  'Pitch delay': (W, H) => pitchPicture(W, H),
  'Reverse delay': (W, H) => reverseDelayPicture(W, H),
  'Multi-tap': (W, H) => multiTapPicture(W, H),
  'Granular delay': (W, H) => granularPicture(W, H),
  Stutter: (W, H, f) => stutterPicture(W, H, f),
});
// the Delay with its three new rows, only where a slot asks for them
REVERB_PICS.Delay = (W, H, f) => f.more ? delayMorePicture(W, H) : delayPicture(W, H);
const reverbRowsBefore = reverbRows;
reverbRows = f => { // eslint-disable-line no-func-assign
  if (f.n === 'Delay') return DELAY_MORE.map(([n, v, p]) => `<div class="param"><span>${n}</span><span class="v">${v}</span><div class="g" data-drag="param"><i style="width:${p * 100}%"></i></div></div>`).join('');
  if (f.n === 'Stutter' && f.held) return DELAY_ROWS.Stutter.map(([n, v, p]) => n === 'Hold' ? `<div class="param"><span>Hold</span><span class="v" style="color:var(--accent)">On</span><div class="g" data-drag="param"><i style="width:100%"></i></div></div>` : `<div class="param"><span>${n}</span><span class="v">${v}</span><div class="g" data-drag="param"><i style="width:${p * 100}%"></i></div></div>`).join('');
  return reverbRowsBefore(f);
};
// the as-built Delay takes the path of the old rows: REVERB_ROWS has no Delay, so only a `more` slot reaches the new ones
const builtinInnerBefore = builtinInner;
builtinInner = (t, i) => { // eslint-disable-line no-func-assign
  const f = t.fx[i];
  if (f.n === 'Delay' && f.more) { REVERB_ROWS.Delay = DELAY_MORE; try { return builtinInnerBefore(t, i); } finally { delete REVERB_ROWS.Delay; } }
  return builtinInnerBefore(t, i);
};

// ---------- two states to jump to: the FX bus holds the delays, four open at a time ----------
DEMOS.delays1 = () => { reverbDemo(['Tape echo', 'Pitch delay', 'Reverse delay', 'Multi-tap'], {}); byId('fx').fx[0].runaway = true; S.msg = 'Four of the delays on the FX bus; the tape echo is past 100 % and running away'; };
DEMOS.delays2 = () => { reverbDemo(['Delay', 'Granular delay', 'Stutter', 'Tape echo'], { Delay: { more: true }, Stutter: { held: true } }); S.msg = 'The Delay with Duck, Right and Diffuse; a stutter held at 1/16'; };
