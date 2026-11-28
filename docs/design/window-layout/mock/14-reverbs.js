// The mock of the window, 14 of 14: the reverbs proposed in #reverbs: their rows, their pictures, two states to jump to.
'use strict';

// Each row: name, value as shown, where its bar stands (0 to 1).
const REVERB_ROWS = {
  Reverb: [['Size', '62 %', .62], ['Decay', '2.4 s', .5], ['Pre-delay', '18 ms', .2], ['Damping', '40 %', .4], ['Modulation', '0 %', 0], ['Low cut', '100 Hz', .1], ['High cut', '8.00 kHz', .37], ['Width', '100 %', 1], ['Mix', '100 %', 1], ['Freeze', 'Off', 0]],
  Shimmer: [['Size', '80 %', .8], ['Decay', '6.0 s', .6], ['Damping', '30 %', .3], ['Pitch', '+12 st', .6], ['Shimmer', '45 %', .45], ['Modulation', '40 %', .4], ['Low cut', '200 Hz', .2], ['High cut', '9.00 kHz', .42], ['Width', '100 %', 1], ['Mix', '100 %', 1], ['Freeze', 'Off', 0]],
  Plate: [['Decay', '1.8 s', .4], ['Pre-delay', '10 ms', .1], ['Size', '70 %', .7], ['Damping', '35 %', .35], ['Bandwidth', '12.0 kHz', .6], ['Modulation', '25 %', .25], ['Low cut', '150 Hz', .15], ['Width', '100 %', 1], ['Mix', '100 %', 1], ['Freeze', 'Off', 0]],
  Spring: [['Decay', '2.0 s', .4], ['Springs', '2', .5], ['Tension', '50 %', .5], ['Drip', '60 %', .6], ['Low cut', '200 Hz', .2], ['High cut', '5.00 kHz', .25], ['Mix', '100 %', 1]],
  'Gated reverb': [['Size', '90 %', .9], ['Decay', '3.0 s', .55], ['Note', '1/8', .4], ['Length', '250 ms', .35], ['Release', '20 ms', .2], ['Threshold', '−30.0 dB', .55], ['Low cut', '120 Hz', .12], ['High cut', '10.0 kHz', .5], ['Width', '100 %', 1], ['Mix', '100 %', 1]],
  'Reverse reverb': [['Note', '1/4', .5], ['Length', '500 ms', .5], ['Size', '70 %', .7], ['Decay', '2.0 s', .4], ['Curve', 'Swell', 0], ['Low cut', '150 Hz', .15], ['High cut', '8.00 kHz', .37], ['Mix', '100 %', 1]],
  Convolution: [['Response', 'Moody Room', 0], ['Length', '100 %', 1], ['Stretch', '100 %', .5], ['Pre-delay', '0 ms', 0], ['Low cut', 'Off', 0], ['High cut', 'Off', 1], ['Width', '100 %', 1], ['Mix', '100 %', 1]],
  Cloud: [['Grain', '80 ms', .35], ['Density', '60 %', .6], ['Spread', '1.2 s', .4], ['Pitch', '±7 st', .3], ['Feedback', '50 %', .5], ['Decay', '4.0 s', .5], ['Damping', '40 %', .4], ['Width', '100 %', 1], ['Mix', '100 %', 1], ['Freeze', 'Off', 0]],
};
Object.assign(BUILTIN_PARAMS, REVERB_ROWS);
const REVERBS = Object.keys(REVERB_ROWS);

// the lows and highs dying away after the pre-delay; frozen, both hold where they were
function decayPicture(W, H, o = {}) {
  const pre = o.pre ?? 14, x0 = 6 + pre, bot = H - 14, y = db => 6 + (-db / 60) * (bot - 6), span = W - x0 - 6;
  if (o.frozen) {
    const at = x0 + span * .35;
    return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="M${x0} ${bot} L${x0} ${y(0)} L${at} ${y(-14)} L${W - 6} ${y(-14)}" fill="none" stroke="var(--text)" stroke-width="1.4"/><path d="M${x0} ${y(-3)} L${at} ${y(-22)} L${W - 6} ${y(-22)}" fill="none" stroke="var(--dim)" stroke-width="1.4"/>
      <line x1="${at}" x2="${at}" y1="6" y2="${bot}" stroke="var(--accent)" stroke-dasharray="2 3"/><text class="gt" x="${W - 6}" y="14" text-anchor="end" style="fill:var(--accent)">Frozen</text><text class="gt" x="${at + 3}" y="${bot - 3}">held</text></svg>`;
  }
  const lows = span * (o.lows ?? .8), highs = lows * (o.highs ?? .6);
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="M6 ${bot} L${x0} ${bot} L${x0} ${y(0)} L${x0 + lows} ${bot}" fill="none" stroke="var(--text)" stroke-width="1.4"/><path d="M${x0} ${y(0)} L${x0 + highs} ${bot}" fill="none" stroke="var(--dim)" stroke-width="1.4"/>
    ${o.extra || ''}<text class="gt" x="${W - 6}" y="14" text-anchor="end">lows</text><text class="gt" x="${W - 6}" y="25" text-anchor="end" style="fill:var(--dim)">highs</text><text class="gt" x="6" y="${H - 3}">0</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">${o.span || '3.0 s'}</text></svg>`;
}
// what the tail holds over time and pitch: the sound itself, then each step up later and quieter
function shimmerPicture(W, H, frozen) {
  const bot = H - 14, rows = [['0', bot - 8], ['+12', bot - 38], ['+24', bot - 68]], x = s => 8 + s / 6 * (W - 16);
  const blob = (a, b, yy, op) => `<path d="M${x(a)} ${yy} C${x(a + .3)} ${yy - 9} ${x(b - 1)} ${yy - 6} ${x(b)} ${yy} C${x(b - 1)} ${yy + 6} ${x(a + .3)} ${yy + 9} ${x(a)} ${yy} Z" fill="var(--accent)" opacity="${op}"/>`;
  const held = frozen ? `<line x1="${x(2.6)}" x2="${x(2.6)}" y1="4" y2="${bot}" stroke="var(--accent)" stroke-dasharray="2 3"/>` : '';
  const end = frozen ? 6 : null;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}">${rows.map(([n, yy]) => `<line class="gl" x1="26" x2="${W - 6}" y1="${yy}" y2="${yy}" stroke-dasharray="2 3"/><text class="gt" x="4" y="${yy + 3}">${n}</text>`).join('')}
    ${blob(.2, end ?? 3.4, rows[0][1], .9)}${blob(.7, end ?? 4.6, rows[1][1], .55)}${blob(1.5, end ?? 5.8, rows[2][1], .28)}${held}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end" style="${frozen ? 'fill:var(--accent)' : ''}">${frozen ? 'Frozen' : '+12 st · 45 %'}</text><text class="gt" x="26" y="${H - 3}">0</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">6 s</text></svg>`;
}
// the springs' repeats, each a chirp: the highs arrive after the lows, so it drips
function springPicture(W, H) {
  const bot = H - 14, x = ms => 8 + ms / 600 * (W - 16);
  const chirps = [0, 1, 2, 3, 4].map(k => { const t = 40 + k * 110, a = .85 ** k * (bot - 14);
    return `<path d="M${x(t)} ${bot} Q${x(t + 18)} ${bot - a * .3} ${x(t + 34)} ${bot - a}" fill="none" stroke="var(--accent)" stroke-width="2" opacity="${(1 - k * .17).toFixed(2)}"/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${bot}" y2="${bot}"/>${chirps}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">2 springs · 110 ms</text><text class="gt" x="8" y="12">highs ↑</text><text class="gt" x="8" y="${H - 3}">0</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">0.6 s</text></svg>`;
}
// the wet sound's level: the room swells in, holds for the length, and is cut; dashed, the room it cut off
function gatedPicture(W, H) {
  const bot = H - 14, x = ms => 8 + ms / 600 * (W - 16), top = 18;
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><path d="M${x(0)} ${bot} L${x(0)} ${top + 10} L${x(40)} ${top} L${x(250)} ${top + 6} L${x(270)} ${bot} Z" fill="color-mix(in srgb, var(--accent) 22%, transparent)" stroke="var(--accent)"/>
    <path d="M${x(250)} ${top + 6} C${x(340)} ${top + 30} ${x(450)} ${bot - 18} ${x(600)} ${bot - 4}" fill="none" stroke="var(--dim)" stroke-dasharray="3 3"/>
    <line class="gl" x1="${x(250)}" x2="${x(250)}" y1="4" y2="${bot}" stroke-dasharray="2 3"/><text class="gt" x="${x(250) + 3}" y="${bot - 4}">cut</text>
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">1/8 · 250 ms</text><text class="gt" x="8" y="${H - 3}">0</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">0.6 s</text></svg>`;
}
// each length of the tail played backwards: it swells after the hit and stops on the next beat
function reversePicture(W, H) {
  const bot = H - 14, x = b => 8 + b / 4 * (W - 16);
  const swells = [0, 1, 2, 3].map(b => `<path d="M${x(b)} ${bot} C${x(b + .5)} ${bot - 4} ${x(b + .85)} ${bot - 30} ${x(b + 1)} 16 L${x(b + 1)} ${bot} Z" fill="color-mix(in srgb, var(--accent) 25%, transparent)" stroke="var(--accent)"/>`).join('');
  const hits = [0, 1, 2, 3].map(b => `<line x1="${x(b)}" x2="${x(b)}" y1="${bot - 22}" y2="${bot}" stroke="var(--text)" stroke-width="2"/>`).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${bot}" y2="${bot}"/>${swells}${hits}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end">1/4 · 500 ms</text><text class="gt" x="8" y="${H - 3}">hits</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">1 bar</text></svg>`;
}
// the impulse response it plays, as a waveform; empty, where to drop one
function convolutionPicture(W, H, empty) {
  const bot = H - 14, mid = (bot + 4) / 2;
  if (empty) return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><rect x="6" y="6" width="${W - 12}" height="${bot - 6}" rx="4" fill="none" stroke="var(--faint)" stroke-dasharray="4 3"/><text class="gt" x="${W / 2}" y="${mid}" text-anchor="middle">Drop an impulse response here</text><text class="gt" x="${W / 2}" y="${mid + 12}" text-anchor="middle">or click to choose one</text></svg>`;
  const r = rng(11); let top = '', low = '';
  for (let i = 0; i <= 110; i++) { const xx = 8 + i / 110 * (W - 16), env = i < 3 ? 1 : Math.exp(-i / 26) * (.55 + .45 * r()), a = env * (mid - 8); top += (top ? 'L' : 'M') + xx.toFixed(1) + ' ' + (mid - a).toFixed(1); low = 'L' + xx.toFixed(1) + ' ' + (mid + a).toFixed(1) + low; }
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${mid}" y2="${mid}"/><path d="${top} ${low} Z" fill="color-mix(in srgb, var(--accent) 30%, transparent)" stroke="var(--accent)" stroke-width=".8"/>
    <text class="gt" x="8" y="12">Moody Room</text><text class="gt" x="${W - 6}" y="12" text-anchor="end">stereo · 1.4 s</text><text class="gt" x="8" y="${H - 3}">0</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">1.4 s</text></svg>`;
}
// the grains that sound now: where in the last seconds each was taken, and how far it was moved in pitch
function cloudPicture(W, H, frozen) {
  const bot = H - 14, r = rng(5), x = s => 8 + s / 1.2 * (W - 16), y = st => (bot + 4) / 2 - st / 7 * ((bot - 8) / 2);
  const dots = Array.from({ length: 44 }, () => { const s = r() * 1.2, st = [-7, 0, 0, 5, 7, 12][Math.floor(r() * 6)] * (r() > .3 ? 1 : 0) + (r() - .5) * 1.5;
    return `<circle cx="${x(s).toFixed(1)}" cy="${Math.max(6, Math.min(bot - 2, y(st))).toFixed(1)}" r="${(1.5 + r() * 2.5).toFixed(1)}" fill="var(--accent)" opacity="${(.3 + r() * .6).toFixed(2)}"/>`; }).join('');
  return `<svg class="bipic" viewBox="0 0 ${W} ${H}"><line class="gl" x1="8" x2="${W - 8}" y1="${y(0)}" y2="${y(0)}" stroke-dasharray="2 3"/>${dots}
    <text class="gt" x="${W - 6}" y="12" text-anchor="end" style="${frozen ? 'fill:var(--accent)' : ''}">${frozen ? 'Frozen' : '±7 st · 60 %'}</text><text class="gt" x="8" y="${H - 3}">now</text><text class="gt" x="${W - 6}" y="${H - 3}" text-anchor="end">1.2 s ago</text></svg>`;
}
const frozenFx = f => f.frozen;
const REVERB_PICS = {
  Reverb: (W, H, f) => decayPicture(W, H, { frozen: frozenFx(f) }),
  Shimmer: (W, H, f) => shimmerPicture(W, H, frozenFx(f)),
  Plate: (W, H, f) => decayPicture(W, H, { frozen: frozenFx(f), pre: 8, lows: .62, highs: .8, span: '2.5 s' }),
  Spring: (W, H) => springPicture(W, H),
  'Gated reverb': (W, H) => gatedPicture(W, H),
  'Reverse reverb': (W, H) => reversePicture(W, H),
  Convolution: (W, H, f) => convolutionPicture(W, H, f.empty),
  Cloud: (W, H, f) => cloudPicture(W, H, frozenFx(f)),
};
// a frozen one says so in its rows too
function reverbRows(f) {
  return (REVERB_ROWS[f.n] || []).map(([n, v, p]) => n === 'Freeze' && f.frozen ? [n, 'On', 1] : [n, v, p])
    .map(([n, v, p]) => `<div class="param"><span>${n}</span><span class="v" ${n === 'Freeze' && f.frozen ? 'style="color:var(--accent)"' : ''}>${v}</span><div class="g" data-drag="param"><i style="width:${p * 100}%"></i></div></div>`).join('');
}

// ---------- two states to jump to: the FX bus holds the reverbs, four open at a time ----------
const FX_CHAIN = byId('fx').fx;
for (const k of Object.keys(DEMOS)) { const f = DEMOS[k]; DEMOS[k] = () => { byId('fx').fx = FX_CHAIN; f(); }; }
function reverbDemo(names, extra) {
  calm(); const t = byId('fx'); t.fx = names.map(n => ({ n, on: true, ...(extra[n] || {}) }));
  S.sel = new Set(['fx']); S.pathSel = new Set(['fx']); S.lower = false;
  names.forEach((_, i) => openPlug('fx', i)); S.plugwins.forEach((p, k) => { p.x = 40 + k * 244; p.y = 96 + (k % 2) * 26; });
}
DEMOS.reverbs1 = () => { reverbDemo(['Shimmer', 'Plate', 'Gated reverb', 'Reverse reverb'], {}); S.msg = 'Four of the reverbs on the FX bus, each in its own window'; };
DEMOS.reverbs2 = () => { reverbDemo(['Convolution', 'Spring', 'Cloud', 'Reverb'], { Convolution: { empty: false }, Cloud: { frozen: true }, Reverb: { frozen: true } }); S.msg = 'Freeze holds the tail where it is: the Cloud and the Reverb are frozen'; };
