// The string scale of Moody's Piano (crates/moody-dsp/src/fx/piano/scale.rs), and where each string runs in this
// grand. What you see has the lengths, gauges, strike points and hammers of what you hear.
import { curve } from './geom.js';
export const LOW = 21, KEYS = 88;
export const isBlack = (m) => [1, 3, 6, 8, 10].includes(m % 12);
export const NAMES = ['C', 'C♯', 'D', 'E♭', 'E', 'F', 'F♯', 'G', 'A♭', 'A', 'B♭', 'B'];
export const noteName = (m) => NAMES[m % 12] + (Math.floor(m / 12) - 1);

// The piano's own space: x along the keys, y up from the tops of the white keys, z towards the player, 0 at their front.
export const WHITE = 0.0235, BAL = [-0.30, -0.018], STRIKE = -0.532, SY = 0.155, BASS_UP = 0.014;
const whites = []; for (let m = LOW; m < LOW + KEYS; m++) whites.push(isBlack(m) ? null : 0);
let n = 0; for (let i = 0; i < KEYS; i++) if (whites[i] !== null) whites[i] = n++;
const OFF = { 1: -0.0026, 3: 0.0026, 6: -0.0036, 8: 0, 10: 0.0036 };
/** The middle of a key across the keyboard. */
export const keyX = (m) => { const i = m - LOW; return isBlack(m) ? (whites[i - 1] + 1 - 26) * WHITE + OFF[m % 12] : (whites[i] + 0.5 - 26) * WHITE; };
const GAP = 0.018, STEP = 0.01318, BREAKS = [47, 66, 87];
export const hammerX = (m) => (m - 64.5) * STEP + GAP * (BREAKS.filter((b) => m > b).length - 1.5);

export function course(m) {
  const wires = m <= 30 ? 1 : m <= 47 ? 2 : 3, bass = m < 48;
  const core = 0.001 * curve([[21, 1.58], [30, 1.37], [31, 1.24], [47, 1.0], [48, 1.09], [60, 1.0], [72, 0.94], [84, 0.87], [96, 0.82], [108, 0.775]], m);
  const outer = bass ? 0.001 * curve([[21, 4.76], [26, 3.82], [30, 3.30], [31, 2.77], [36, 2.25], [42, 1.80], [47, 1.42]], m) : core;
  const length = bass ? curve([[21, 2.03], [26, 1.95], [30, 1.86], [31, 1.83], [36, 1.68], [42, 1.49], [47, 1.39]], m)
    : Math.exp(curve([[48, 1.245], [60, 0.682], [72, 0.365], [84, 0.193], [96, 0.102], [108, 0.052]].map(([a, b]) => [a, Math.log(b)]), m));
  const strike = curve([[21, 0.127], [48, 0.119], [60, 0.126], [72, 0.120], [84, 0.105], [96, 0.091], [108, 0.084]], m);
  const x = hammerX(m), deg = bass ? curve([[21, 9.5], [47, 13]], m) : curve([[48, -7], [75, 0], [108, 1.5]], m), a = deg * Math.PI / 180;
  const sin = Math.sin(a), cos = Math.cos(a), y = SY + (bass ? BASS_UP : 0), rise = bass ? 0.022 : 0;
  // A place `s` metres along the string from the hammer, away from the player.
  const along = (s, side = 0) => [x + side * cos + s * sin, y + rise * Math.max(0, s) / length, STRIKE - s * cos + side * sin];
  const gap = wires === 1 ? 0 : bass ? 0.0058 : 0.0044;
  return { m, wires, bass, core, outer, length, strike, x, a, y, along, front: -strike * length, back: (1 - strike) * length,
    sides: Array.from({ length: wires }, (_, i) => (i - (wires - 1) / 2) * gap), hitch: curve([[21, 0.13], [47, 0.12], [48, 0.13], [72, 0.10], [108, 0.045]], m),
    hammer: curve([[21, 11.8], [36, 10.6], [60, 6.4], [84, 3.8], [108, 2.8]], m), damper: m < 90 };
}
export const COURSES = Array.from({ length: KEYS }, (_, i) => course(LOW + i));
