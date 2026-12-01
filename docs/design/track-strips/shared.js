// What the mock of the strips takes from the Window Layout page's mock (docs/design/window-layout/mock):
// the icons it draws, the fader's law, the texts of a level and a pan, the pan's knob. Keep them as they are there.
'use strict';

// 01-base.js
const IC = {
  stop: '<rect class="f" x="4" y="4" width="8" height="8" rx="1.2"/>',
  play: '<path class="f" d="M5 3.2v9.6L12.8 8z"/>',
  mixer: '<path d="M4 2.5v11M8 2.5v11M12 2.5v11"/><rect class="f" x="2.5" y="8.5" width="3" height="2.2" rx=".6"/><rect class="f" x="6.5" y="4.5" width="3" height="2.2" rx=".6"/><rect class="f" x="10.5" y="9.5" width="3" height="2.2" rx=".6"/>',
  instrument: '<rect x="1.5" y="3.5" width="13" height="9" rx="1"/><path d="M5.5 3.5v5.5M8 3.5v5.5M10.5 3.5v5.5"/>',
  speaker: '<path d="M2.5 6h2.5L8.5 3v10L5 10H2.5z"/><path d="M11 5.5a3.5 3.5 0 010 5"/>',
  right: '<path class="f" d="M5.5 3.5L11 8l-5.5 4.5z"/>',
  fdown: '<path class="f" d="M3.5 5.5L8 11l4.5-5.5z"/>',
};
const ic = (n, cls = '') => `<svg class="ic ${cls}" viewBox="0 0 16 16" aria-hidden="true">${IC[n] || ''}</svg>`;
const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const LAW = [[-150, 0], [-60, .04], [-48, .1], [-36, .2], [-24, .34], [-12, .54], [-6, .66], [0, .78], [6, .9], [12, 1]];
function dbToPos(db) { for (let i = 1; i < LAW.length; i++) if (db <= LAW[i][0]) { const [a, pa] = LAW[i - 1], [b, pb] = LAW[i]; return pa + (pb - pa) * (db - a) / (b - a); } return 1; }
function posToDb(p) { p = Math.max(0, Math.min(1, p)); for (let i = 1; i < LAW.length; i++) if (p <= LAW[i][1]) { const [a, pa] = LAW[i - 1], [b, pb] = LAW[i]; return a + (b - a) * (p - pa) / (pb - pa); } return 12; }
const dbText = db => db <= -100 ? '-∞' : (db > 0 ? '+' : '') + db.toFixed(1);
const panText = p => Math.abs(p) < 1 ? 'C' : (p < 0 ? 'L' : 'R') + Math.round(Math.abs(p));

// 02-top-and-headers.js
function knobInner(p) {
  const r = 7, pt = (deg, rr) => { const a = deg * Math.PI / 180; return [(10 + rr * Math.sin(a)).toFixed(2), (10 - rr * Math.cos(a)).toFixed(2)]; };
  const a = p / 100 * 135, [sx, sy] = pt(-135, r), [ex, ey] = pt(135, r), [vx, vy] = pt(a, r), [px, py] = pt(a, 6.5), [qx, qy] = pt(a, 2.5);
  const lit = Math.abs(p) < 1 ? '' : `<path class="kv" d="M10 3 A${r} ${r} 0 0 ${a > 0 ? 1 : 0} ${vx} ${vy}" fill="none" stroke-width="2" stroke-linecap="round"/>`;
  return `<path class="kt" d="M${sx} ${sy} A${r} ${r} 0 1 1 ${ex} ${ey}" fill="none" stroke-width="2" stroke-linecap="round"/>${lit}<path class="kp" d="M${qx} ${qy} L${px} ${py}" stroke-width="1.6" stroke-linecap="round"/>`;
}
function rng(seed) { let s = seed >>> 0; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; }

// 05-project.js
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
