// Two hands made of smoke. Their bones keep their length. For each chord a search finds how a hand would lie on it: where the
// wrist is, how it turns, tips and rises, and where on its key each finger lands. The fingers then bend to get there.
// Everything is worked out for a right hand; the left is its mirror image.
import * as THREE from 'three';
import { V, clamp, lerp, smooth } from './geom.js';
import { HAND } from './handmesh.js';
import { keyX, isBlack, WHITE, LOW } from './scale.js';
import { noise } from './mats.js';
import { travel } from './action.js';

const bytes = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const J = HAND.rest.map((c) => c.map((p) => V(...p)));                  // thumb, index, middle, ring, little: joints to the tip
const SIZE = 1.10, TIP = 0.0070, DEEP = 0.0075, REST = [0, 1.35, 2.4, 3.4, 4.35];                    // where relaxed fingers fall, in white keys from the thumb
const basis = (f, r) => new THREE.Matrix4().makeBasis(r, V().crossVectors(r, f), f.clone().negate());

// ---- one finger: a chain of three bones in a plane. `x` bends the middle joint, the last follows it; `lift` turns the first.
const BONES = J.map((c, f) => { const [a, b, l] = [0, 1, 2].map((i) => c[i].distanceTo(c[i + 1])), k = f ? 0.62 : 0.8, top = f ? 1.75 : 1.05, N = 96, reach = [], dir = [];
  for (let i = 0; i <= N; i++) { const x = top * i / N, u = a + b * Math.cos(x) + l * Math.cos((1 + k) * x), v = b * Math.sin(x) + l * Math.sin((1 + k) * x); reach.push(Math.hypot(u, v)); dir.push(Math.atan2(v, u)); }
  return { a, b, l, k, top, N, reach, dir }; });
/** How far each finger opens sideways (least, at ease, most) and turns down at the knuckle. */
const OPEN = [[0.22, 0.72, 1.22], [-0.46, -0.10, 0.20], [-0.24, -0.02, 0.24], [-0.18, 0.09, 0.38], [-0.06, 0.20, 0.72]], DOWN = [-0.42, 0.42, 1.35], BEND = [0.30, 0.86, 0.90, 0.86, 0.78];
const SIDE = [0.93, -0.36, 0];                                            // the thumb bends across the palm, towards the little finger
const O = { open: 0, down: 0, x: 0, err: 0, tip: [0, 0, 0] };
/** Bends finger `f` so that its tip gets to (x, y, z) in the hand, as near as the joints let it. */
function bend(f, x, y, z) {
  const B = BONES[f], M = J[f][0], [lo, , hi] = OPEN[f]; x -= M.x; y -= M.y; z -= M.z;
  const wants = Math.atan2(f ? x : -x, -z), open = Math.min(hi, Math.max(lo, wants)), flat = Math.max(0.004, Math.hypot(x, z) * Math.cos(wants - open)), r = Math.hypot(flat, y);
  let i = 0, j = B.N; while (j - i > 1) { const m = (i + j) >> 1; if (B.reach[m] > r) i = m; else j = m; }
  const k = Math.min(1, Math.max(0, (B.reach[i] - r) / (B.reach[i] - B.reach[j]))), at = B.dir[i] + (B.dir[j] - B.dir[i]) * k, long = B.reach[i] + (B.reach[j] - B.reach[i]) * k; O.x = B.top * (i + k) / B.N; O.open = open;
  const el = Math.atan2(-y, flat);
  if (f) { O.down = Math.min(DOWN[2], Math.max(DOWN[0], el - at)); const e = O.down + at, h = long * Math.cos(e); O.tip = [M.x + h * Math.sin(open), M.y - long * Math.sin(e), M.z - h * Math.cos(open)]; }
  else { O.down = Math.min(0.62, Math.max(-0.42, el)); const h = long * Math.cos(O.down); O.tip = [M.x - h * Math.sin(open), M.y - long * Math.sin(O.down), M.z - h * Math.cos(open)]; }
  O.err = Math.hypot(O.tip[0] - M.x - x, O.tip[1] - M.y - y, O.tip[2] - M.z - z); return O;
}
/** Where a finger's tip is when nothing is asked of it: curved, under its knuckle's arch. */
const EASE = J.map((c, f) => { const B = BONES[f], i = Math.round(BEND[f] / B.top * B.N), r = B.reach[i], open = OPEN[f][1], e = f ? DOWN[1] + B.dir[i] - 0.06 * (f === 4) : 0.34; const h = r * Math.cos(e); return [c[0].x + (f ? 1 : -1) * h * Math.sin(open), c[0].y - r * Math.sin(e), c[0].z - h * Math.cos(open)]; });

// ---- the hand on the keys: a pose is [x, y, z, yaw, pitch, roll] of the wrist
const turn = (P) => { const [cy, sy, cx, sx, cz, sz] = [Math.cos(P[3]), Math.sin(P[3]), Math.cos(P[4]), Math.sin(P[4]), Math.cos(P[5]), Math.sin(P[5])];
  return [cy * cz + sy * sx * sz, -cy * sz + sy * sx * cz, sy * cx, cx * sz, cx * cz, -sx, -sy * cz + cy * sx * sz, sy * sz + cy * sx * cz, cy * cx]; };
const out = (P, m, a) => [0, 1, 2].map((i) => P[i] + SIZE * (m[3 * i] * a[0] + m[3 * i + 1] * a[1] + m[3 * i + 2] * a[2]));
const into = (P, m, a) => { const x = (a[0] - P[0]) / SIZE, y = (a[1] - P[1]) / SIZE, z = (a[2] - P[2]) / SIZE; return [m[0] * x + m[3] * y + m[6] * z, m[1] * x + m[4] * y + m[7] * z, m[2] * x + m[5] * y + m[8] * z]; };
/** The forearm comes from an elbow beside the body, which goes only half the way with the hand. */
const armYaw = (x) => clamp(Math.atan2(-(x - 0.27) * 0.52, 0.27), -0.62, 0.62);
/** Where a finger may land on a key: anywhere it is wide enough, which is not much between two black ones. */
const land = (p, f, s, inn, near) => {
  const black = isBlack(p), x = s * keyX(p), z = black ? clamp(near[2], -0.094, -0.066) : clamp(near[2], inn ? -0.074 : -0.050, f === 0 ? -0.013 : -0.018), w = black ? 0.0022 : z < -0.046 ? 0.0012 : 0.0055; return [x + clamp(near[0] - x, -w, w), black ? 0.0130 : 0, z]; };
/** The pose for some notes {p, f, w}, with `at` the place a held one already has. Leaves in each where it lands and by how much it is missed. */
function lie(ns, s, from) {
  const inn = ns.some((n) => isBlack(n.p)); let sum = 0, mean = 0, px = 0; for (const n of ns) { sum += n.w; mean += n.w * n.f; px += n.w * (s * keyX(n.p) - (REST[n.f] - 2.25) * WHITE); } mean /= sum; px /= sum;
  const lean = ns.length > 2 ? 0 : (2 - mean) * 0.045;                   // a lone thumb or little finger tips the hand its way
  const cost = (P, keep) => {
    const m = turn(P); let c = 0;
    for (const n of ns) { const at = n.at ?? land(n.p, n.f, s, inn, out(P, m, EASE[n.f])), a = into(P, m, [at[0], at[1] + TIP - DEEP, at[2]]), o = bend(n.f, a[0], a[1], a[2]), e = o.err * SIZE / 0.0015;
      c += n.w * (e * e + 1.5 * (o.open - OPEN[n.f][1]) ** 2 + 0.7 * (o.x - BEND[n.f]) ** 2 + (n.f ? 0.9 * (o.down - DOWN[1]) ** 2 : 0.8 * (o.down - 0.2) ** 2)); if (keep) { n.lands = at; n.miss = o.err * SIZE; } }
    c += 6 * (P[3] - armYaw(P[0])) ** 2 + 5 * (P[4] - 0.10) ** 2 + 7 * (P[5] + 0.05 - lean) ** 2 + ((P[1] - 0.050) / 0.022) ** 2 + ((P[2] - 0.105) / 0.07) ** 2 * 0.5 + Math.max(0, 0.034 - P[1]) * 900 + Math.max(0, 0.062 - P[2]) * 300;
    return from ? c + 0.15 * ((P[0] - from[0]) / 0.05) ** 2 + 0.3 * ((P[2] - from[2]) / 0.04) ** 2 : c; };
  const P = [px, 0.050, inn ? 0.085 : 0.115, armYaw(px), 0.10, lean - 0.05], step = [0.012, 0.007, 0.012, 0.12, 0.07, 0.08]; let c = cost(P);
  for (let round = 0; round < 40; round++) { let moved = false;
    for (let i = 0; i < 6; i++) for (const d of [step[i], -step[i]]) { P[i] += d; const n = cost(P); if (n < c - 1e-7) { c = n; moved = true; break; } P[i] -= d; }
    if (!moved) { for (let i = 0; i < 6; i++) step[i] *= 0.5; if (step[0] < 0.0004) break; } }
  cost(P, true); return P;
}

function geometry() {
  const q = new Uint16Array(bytes(HAND.v).buffer), g = new THREE.BufferGeometry(), n = q.length / 3, p = new Float32Array(n * 3);
  for (let i = 0; i < n * 3; i++) p[i] = lerp(HAND.lo[i % 3], HAND.hi[i % 3], q[i] / 65535);
  g.setAttribute('position', new THREE.BufferAttribute(p, 3)); g.setIndex(new THREE.BufferAttribute(new Uint16Array(bytes(HAND.f).buffer), 1)); g.computeVertexNormals();
  g.setAttribute('aJ', new THREE.BufferAttribute(bytes(HAND.j), 4)); g.setAttribute('aW', new THREE.BufferAttribute(bytes(HAND.w), 4, true)); return g;
}
const vert = `attribute vec4 aJ, aW; uniform mat4 uB[16], uArm; varying vec3 vN, vP, vL;
  void main() { mat4 b = uB[int(aJ.x + .5)] * aW.x + uB[int(aJ.y + .5)] * aW.y + uB[int(aJ.z + .5)] * aW.z + uB[int(aJ.w + .5)] * aW.w;
    float el = smoothstep(-.016, .036, position.z); vec4 q = b * vec4(position, 1.); vec3 n = mat3(b) * normal; q = mix(q, uArm * q, el); n = mix(n, mat3(uArm) * n, el);   // the wrist: the forearm keeps its own way
    vec4 w = modelMatrix * q; vN = normalize(mat3(modelMatrix) * n); vP = w.xyz; vL = position; gl_Position = projectionMatrix * viewMatrix * w; }`;
const frag = `uniform sampler2D tNoise; uniform float uTime, uShow; uniform vec3 uLamp; varying vec3 vN, vP, vL;
  void main() { vec3 v = normalize(cameraPosition - vP), n = normalize(vN); if (dot(n, v) < 0.) n = -n;
    float rim = pow(1. - max(dot(n, v), 0.), 2.1);
    float a = texture2D(tNoise, vP.xz * 2.3 + vec2(0., uTime * .021)).r, b = texture2D(tNoise, vP.xy * 5.1 + vec2(uTime * .017, -uTime * .045)).g, wisp = smoothstep(.25, .8, a * .55 + b * .45);
    vec3 l = uLamp - vP; float d2 = dot(l, l); float lit = max(dot(n, normalize(l)) * .6 + .4, 0.) / max(d2, .3);
    float arm = 1. - smoothstep(.035, .19, vL.z + (b - .5) * .10);
    float body = (.035 + .11 * wisp + 1.15 * rim * (.55 + .75 * wisp)) * arm * uShow;
    vec3 c = mix(vec3(.62, .80, .86), vec3(1., .80, .56), clamp(lit * 1.5, 0., 1.)) * (.20 + 1.9 * lit);
    gl_FragColor = vec4(c * body, clamp(body * .95 + .20 * arm * uShow, 0., .92)); }`;

const Q = new THREE.Quaternion(), Q2 = new THREE.Quaternion(), BACK = V(0, 0, 1), aim = (B, x) => { const i = x / B.top * B.N, j = Math.min(B.N - 1, Math.floor(i)); return lerp(B.dir[j], B.dir[j + 1], i - j); };

class Hand {
  constructor(geo, side, parent) {
    this.side = side; this.s = side ? 1 : -1; this.B = Array.from({ length: 16 }, () => new THREE.Matrix4());
    const uniforms = this.u = { uB: { value: this.B }, uArm: { value: new THREE.Matrix4() }, tNoise: noise, uTime: { value: 0 }, uShow: { value: 0 }, uLamp: { value: V(0.3, 2.3, 0.2) } };
    const o = { uniforms, vertexShader: vert, fragmentShader: frag, side: THREE.DoubleSide };
    this.g = new THREE.Group(); this.g.scale.set(this.s * SIZE, SIZE, SIZE); parent.add(this.g);
    const pre = new THREE.Mesh(geo, new THREE.ShaderMaterial({ ...o, fragmentShader: 'void main(){gl_FragColor=vec4(0.);}', colorWrite: false })); pre.renderOrder = 10;
    const see = new THREE.Mesh(geo, new THREE.ShaderMaterial({ ...o, transparent: true, depthWrite: false, depthFunc: THREE.LessEqualDepth, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor })); see.renderOrder = 11;
    pre.frustumCulled = see.frustumCulled = false; this.g.add(pre, see); this.meshes = [pre, see];
    this.P = [0.22, 0.10, 0.20, 0, 0.1, 0]; this.to = [...this.P]; this.tips = J.map(() => [0, 0, 0]); this.err = [0, 0, 0, 0, 0]; this.opens = J.map((c, f) => OPEN[f][1]); this.show = 0; this.live = new Map(); this.lastLive = -9;
    this.at0 = J.map((c, f) => { const d = c[3].clone().sub(c[0]), r = f ? V(-d.z, 0, d.x).normalize() : this.across(d.normalize()); return [0, 1, 2].map((i) => { const w = c[i + 1].clone().sub(c[i]).normalize(); return basis(w, r.clone().addScaledVector(w, -r.dot(w)).normalize()).transpose(); }); });
  }
  /** The line the thumb's joints turn about, when it points along `d`. */
  across(d) { const m = V(...SIDE); m.addScaledVector(d, -m.dot(d)).normalize(); return V().crossVectors(d, m).normalize(); }
  /** Puts the hand at its pose and bends each finger to its tip's place (the piano's space, mirrored for the left). */
  solve() {
    const P = this.P, m = turn(P), g = this.g; g.position.set(P[0] * this.s, P[1], P[2]); g.rotation.set(P[4], P[3] * this.s, P[5] * this.s, 'YXZ'); this.B[0].identity();
    for (let f = 0; f < 5; f++) { const a = into(P, m, this.tips[f]), o = bend(f, a[0], a[1], a[2]); this.err[f] = o.err * SIZE * 1000; this.opens[f] = o.open; this.pose(f, o); }
    // The forearm, from the wrist to the elbow, seen from the hand; it turns over by half of what the hand does.
    const yaw = armYaw(P[0]), d = into([0, 0, 0], m, [Math.sin(yaw), clamp((0.045 - P[1]) * 2.2, -0.35, 0.2), Math.cos(yaw)]), v = V(clamp(d[0] / d[2], -0.6, 0.6), clamp(d[1] / d[2], -0.6, 0.6), 1).normalize();
    this.u.uArm.value.makeRotationFromQuaternion(Q.setFromUnitVectors(BACK, v).multiply(Q2.setFromAxisAngle(BACK, -P[5] * 0.5)));
  }
  pose(f, o) {
    const c = J[f], B = BONES[f], L = [B.a, B.b, B.l], s = Math.sin(o.open), k = Math.cos(o.open); let r, dir, w, p = c[0].clone(), th;
    if (f) { dir = V(s, 0, -k); r = V(k, 0, s); th = o.down; w = (a) => V(dir.x * Math.cos(a), -Math.sin(a), dir.z * Math.cos(a)); }
    else { const h = Math.cos(o.down); dir = V(-s * h, -Math.sin(o.down), -k * h); r = this.across(dir); const n = V().crossVectors(r, dir); th = -aim(B, o.x); w = (a) => dir.clone().multiplyScalar(Math.cos(a)).addScaledVector(n, Math.sin(a)); }
    [0, o.x, B.k * o.x].forEach((a, i) => { th += a; const d = w(th); this.put(1 + 3 * f + i, basis(d, r).multiply(this.at0[f][i]), p, c[i]); p = p.clone().addScaledVector(d, L[i]); });
  }
  put(n, rot, to, from) { this.B[n].copy(rot).setPosition(0, 0, 0); const f = from.clone().applyMatrix4(this.B[n]); this.B[n].setPosition(to.x - f.x, to.y - f.y, to.z - f.z); }
}
/** Whether a finger still gets to its key from a pose. */
const reach = (P, n) => { const a = into(P, turn(P), [n.at[0], n.at[1] + TIP - DEEP, n.at[2]]); return bend(n.f, a[0], a[1], a[2]).err * SIZE < ROLL; };
const RATE = 120, ROLL = 0.0025;                                         // the hands' path has this many points a second; a finger that misses by more has to let go
/** The surface under a finger that waits: up over the black keys, down in front of them. */
const top = (z) => 0.0135 * (1 - smooth(-0.056, -0.038, z));

export class Hands {
  constructor(parent, action, score) {
    const g = geometry(); this.h = [new Hand(g, 0, parent), new Hand(g, 1, parent)]; this.action = action; this.score = score; this.on = true;
    this.plan = [0, 1].map((side) => this.prepare(side, side ? 1 : -1));
  }
  /** The whole piece for one hand: its chords, how it lies on each, and the path of the wrist between them. */
  prepare(side, s) {
    const ns = this.score.notes.filter((n) => n[4] === side).map((n) => ({ t: n[0], end: n[0] + n[1], p: n[2], v: n[3], f: n[5], n })), gs = [];
    for (const n of ns) { const l = gs.at(-1); if (l && n.t - l.t < 0.14 && !l.n.some((m) => m.f === n.f)) l.n.push(n); else gs.push({ t: n.t, n: [n] }); }
    const missed = (l) => l.filter((n) => n.miss > ROLL).sort((a, b) => b.miss - a.miss)[0], drop = (n, t) => { if (t >= n.end) return; n.end = Math.max(n.t + 0.06, t); n.n[1] = n.end - n.t; };
    for (let i = 0; i < gs.length; i++) {
      const g = gs[i], before = gs[i - 1], on = g.n; for (const n of on) for (const m of ns) if (m.f === n.f && m.t < n.t) drop(m, n.t - Math.min(0.22, (n.t - m.t) * 0.45));   // one finger, one key
      let held = ns.filter((m) => m.t < g.t && m.end > g.t + 0.05 && !on.includes(m)); const soft = g.soft ?? [], weigh = () => lie([...on.map((n) => Object.assign(n, { w: soft.length ? 4 : 1 })), ...held.map((n) => Object.assign(n, { w: 0.6 })), ...soft], s, before?.P);
      if (g.rolled) held = held.filter((n) => !before.n.includes(n));
      let P = weigh();
      // What it can't keep hold of it leaves to the pedal, and the key comes up with the finger.
      while (held.length && missed([...on, ...held])) { const far = held.sort((a, b) => Math.abs(keyX(b.p) - s * P[0]) - Math.abs(keyX(a.p) - s * P[0])).shift(); drop(far, g.t - 0.05); P = weigh(); }
      // A chord wider than the hand is rolled: it tips over from the first fingers to the last, and those that can't follow let go.
      if (on.length > 1 && missed(on)) { const last = on.pop(); g.soft = [{ ...last, w: 0.25 }]; gs.splice(i + 1, 0, { t: last.t, n: [last], rolled: true, soft: on.map((n) => ({ ...n, w: 0.25 / on.length })) }); i--; continue; }
      if (g.rolled) for (const n of before.n) { if (reach(P, n)) held.push(n); else drop(n, g.t + 0.03); }
      g.P = P; const m = turn(P); for (const n of [...on, ...held]) n.at ??= n.lands; for (const n of on) { const e = out(P, m, EASE[n.f]); n.off = Math.hypot(e[0] - n.at[0], e[2] - n.at[2]); } g.keep = held; { const x = [...on, ...held, ...soft].map((n) => keyX(n.p)); g.ease = 1 - 0.8 * smooth(0.15, 0.19, Math.max(...x) - Math.min(...x)); } g.v = Math.max(...on.map((n) => n.v)) / 127;
    }
    // When the wrist sets off for the next chord. A key too far from there to be held on the way comes up as it goes.
    for (let i = 1; i < gs.length; i++) { const a = gs[i - 1], b = gs[i], gap = b.t - a.t, far = Math.hypot(b.P[0] - a.P[0], b.P[2] - a.P[2]), tied = ns.filter((n) => n.t <= a.t + 0.14 && n.t < b.t && n.end > a.t && !b.n.includes(n) && !b.keep.includes(n) && !reach(b.P, n)), end = Math.max(a.t, ...tied.map((n) => n.end)) - 0.04;
      b.last = Math.max(...a.n.map((n) => n.t)); b.leave = Math.max(b.last + Math.min(0.06, (b.t - b.last) * 0.2), Math.min(b.t - Math.min(gap * 0.8, 0.20 + far * 2.0), Math.max(b.t - Math.min(0.75, gap * 0.8), end))); for (const n of tied) drop(n, b.leave - 0.02); }
    for (const g of gs) g.end = Math.max(...g.n.map((n) => n.end));
    for (const n of ns) { n.from = n.t - 0.24; for (const m of ns) if (m.f === n.f && m.t < n.t) n.from = Math.max(n.from, m.end); }
    return { gs, by: [0, 1, 2, 3, 4].map((f) => ns.filter((n) => n.f === f)), path: this.path(gs) };
  }
  /** Between chords the wrist leaves as the keys let go, goes over in an arc and is there a little early; it gives when a chord lands and rises out of it. */
  path(gs) {
    const secs = this.score.secs + 1, N = Math.ceil(secs * RATE), raw = [0, 1, 2, 3, 4, 5].map(() => new Float32Array(N)); let i = 0;
    for (let k = 0; k < N; k++) {
      const t = k / RATE; while (i < gs.length && gs[i].t <= t) i++; const a = gs[i - 1], b = gs[i]; let P;
      if (a && b) { const gap = b.t - a.t, leave = b.leave, u = smooth(leave, b.t - Math.min(0.08, gap * 0.2), t), far = Math.hypot(b.P[0] - a.P[0], b.P[2] - a.P[2]), arc = Math.sin(Math.PI * u) * (b.keep.length ? 0.15 : 1);
        P = a.P.map((x, j) => lerp(x, b.P[j], u)); P[1] += arc * Math.min(0.050, 0.004 + far * 0.15 + 0.018 * smooth(0.5, 1.6, b.t - Math.max(a.t, leave))); P[2] += arc * Math.min(0.02, far * 0.05); P[4] -= arc * Math.min(0.30, 0.05 + far * 0.9); P[3] -= (b.P[0] - a.P[0]) * 0.9 * Math.sin(2 * Math.PI * u) * 0.35; }   // the wrist leads, the hand trails after it
      else if (b) { const u = smooth(b.t - 2.2, b.t - 0.25, t); P = b.P.map((x, j) => lerp(x + [0.05, 0.075, 0.10, 0, -0.35, -0.1][j], x, u)); }
      else { const u = smooth(a.end - 0.2, a.end + 2.4, t); P = a.P.map((x, j) => lerp(x, x + [0.03, 0.09, 0.12, 0, -0.45, -0.1][j], u)); }
      // Up before the strike, down into it, and slowly back; the harder and the more alone, the more of it.
      for (let j = i + 1; j >= i - 3; j--) { const g = gs[j]; if (!g) continue; const room = Math.min(1, (g.t - (gs[j - 1]?.t ?? -9)) / 0.55) * (g.keep.length ? 0.5 : 1) * g.ease, d = t - g.t, h = room * (0.3 + g.v);
        if (d < 0 && d > -0.32) { const up = Math.sin(Math.PI * (d + 0.32) / 0.32) ** 2; P[1] += 0.009 * h * up; P[4] -= 0.10 * h * up; } else if (d >= 0 && d < 0.9) { const e = d / 0.11 * Math.exp(1 - d / 0.11); P[1] -= 0.011 * h * e; P[4] += 0.085 * h * e; P[2] -= 0.004 * h * e; } }
      for (let j = 0; j < 6; j++) raw[j][k] = P[j];
    }
    // An arm has weight: its path has no corners.
    const W = Math.round(0.034 * RATE), kernel = Array.from({ length: 4 * W + 1 }, (_, q) => Math.exp(-0.5 * ((q - 2 * W) / W) ** 2)), all = kernel.reduce((a, b) => a + b);
const even = (r) => { const o = new Float32Array(N); for (let k = 0; k < N; k++) { let x = 0; for (let q = 0; q < kernel.length; q++) x += kernel[q] * r[Math.min(N - 1, Math.max(0, k + q - 2 * W))]; o[k] = x / all; } return o; };
    return raw.map((r) => { const o = even(r), more = even(r.map((x, k) => x - o[k])); return o.map((x, k) => x + more[k]); });
  }
  update(t, playing, dt, clock, lamp) {
    this.h.forEach((h, side) => {
      const plan = this.plan[side], s = h.s, live = !playing, tips = h.tips, w = [0, 0, 0, 0, 0], ways = [[], [], [], [], []]; let want = 0, m; h.u.uTime.value = clock; h.u.uLamp.value.copy(lamp);
      if (!live) {
        const { gs, path } = plan, k = clamp(t * RATE, 0, path[0].length - 1.001), i = Math.floor(k), last = gs.at(-1).end;
        for (let j = 0; j < 6; j++) h.P[j] = lerp(path[j][i], path[j][i + 1], k - i) + [0.0008, 0.0011, 0.0010, 0.010, 0.012, 0.012][j] * (Math.sin(t * (0.9 + 0.23 * j) + j * 2 + side * 3) + Math.sin(t * (2.1 + 0.31 * j) + j + side)) * 0.5;   // nobody holds quite still
        m = turn(h.P); want = t < last ? smooth(gs[0].t - 2.6, gs[0].t - 0.9, t) : 1 - smooth(last + 0.3, last + 2.6, t);
        // Each finger's way: from its last key to where it hangs, and on to the next, never before the hand is near.
        for (let f = 0; f < 5; f++) { const e = out(h.P, m, EASE[f]);
          for (const n of plan.by[f]) { if (n.from > t) break; if (t > n.end + 0.16) continue;
            const near = 1 - smooth(n.off + 0.015, n.off + 0.11, Math.hypot(e[0] - n.at[0], e[2] - n.at[2])), u = t < n.t ? smooth(n.from, n.t - Math.min(0.07, travel(n.v)) - 0.015, t) * near : t < n.end ? 1 : (1 - smooth(n.end, n.end + 0.15, t)) * near; if (u <= 0) continue;
            const y = t < n.t ? (0.010 + 0.022 * n.v / 127) * (1 - smooth(n.t - travel(n.v) - 0.06, n.t - travel(n.v), t)) : 0, to = [n.at[0], n.at[1] + TIP + y - this.dip(n.p, n.at[2]), n.at[2]]; ways[f].push([to, u, smooth(n.t - 0.12, n.t + 0.02, t) * (1 - smooth(n.end - 0.05, n.end + 0.05, t))]); w[f] = Math.max(w[f], u); } }
        // An arm gives way to its fingers: where one would lift off its key, the wrist goes with it.
        for (let k = 0; k < 3; k++) { const pull = [0, 0, 0]; let all = 0.3; for (let f = 0; f < 5; f++) for (const [to, , firm] of ways[f]) { const a = into(h.P, m, to), o = bend(f, a[0], a[1], a[2]), q = out(h.P, m, o.tip), c = firm; all += c; for (let i = 0; i < 3; i++) pull[i] += c * (to[i] - q[i]); } for (let i = 0; i < 3; i++) h.P[i] += clamp(pull[i] / all * 1.5, -0.008, 0.008); }
      } else {
        const list = [...h.live.values()]; if (list.length) h.lastLive = clock; want = clock - h.lastLive < 1.6 ? 1 : 0;
        const k = 1 - Math.exp(-dt * 24); for (let j = 0; j < 6; j++) h.P[j] += (h.to[j] - h.P[j]) * k;
        for (const n of list) { w[n.f] = 1; ways[n.f].push([[n.at[0], n.at[1] + TIP - this.dip(n.p, n.at[2]), n.at[2]], 1]); }
      }
      m = turn(h.P);
      for (let f = 0; f < 5; f++) {
        // A finger with nothing to do hangs in its curve over the keys, and goes some of the way with its neighbours.
        const e = [...EASE[f]]; let by = 0, down = 0; for (const o of [f - 1, f + 1]) if (o > 0 && o < 5 && f && w[o]) { by += w[o] * (h.opens[o] - OPEN[o][1]) * 0.45; down += w[o] * 0.003; }
        e[0] += by * 0.075; const p = out(h.P, m, e), floor = top(p[2]) + TIP + (f ? 0.011 : 0.006) - down, y = p[1] - floor; p[1] = floor + (y > 0 ? y : 0) + 0.004 * Math.exp(-Math.abs(y) / 0.004);
        let q = p; for (const [to, u] of ways[f]) q = q.map((x, i) => lerp(x, to[i], u)); if (live) { const k = 1 - Math.exp(-dt * (w[f] ? 55 : 16)); for (let i = 0; i < 3; i++) tips[f][i] += (q[i] - tips[f][i]) * k; } else tips[f] = q;
      }
      h.show += ((this.on ? want : 0) - h.show) * (1 - Math.exp(-dt * (live ? 7 : 5))); h.u.uShow.value = h.show; h.g.visible = h.show > 0.01; h.solve();
    });
  }
  dip(p, z) { return Math.max(0, this.action.keys[p - LOW].d * (z + 0.30) / 0.30); }
  /** The fingers a hand would take some keys with (low to high for it), and what that costs: how far they are from a hand at ease. */
  fingers(ps, s, root, had) {
    const xs = ps.map((p) => s * keyX(p) / WHITE); let best = null;
    const go = (fs) => { if (fs.length < ps.length) { for (let f = (fs.at(-1) ?? -1) + 1; f < 5; f++) go([...fs, f]); return; }
      const at = xs.map((x, i) => x - REST[fs[i]] + 2.25), mid = at.reduce((a, b) => a + b, 0) / at.length; let c = root === null ? 0 : 0.10 * Math.min(6, Math.abs(mid - root / WHITE));
      fs.forEach((f, i) => { const end = f === 0 || f === 4, old = had.get(ps[i]); c += (at[i] - mid) ** 2 * (end ? 0.35 : 1) + (isBlack(ps[i]) ? (f === 0 ? 1.2 : f === 4 ? 0.25 : 0) : 0) + [0.1, 0, 0, 0.1, 0.25][f] + (old !== undefined && old !== f ? 0.3 : 0) + (i && xs[i] - xs[i - 1] < 0.45 * (f - fs[i - 1]) ? 4 : 0); });
      if (!best || c < best.c) best = { fs, c }; };
    if (ps.length < 6) go([]); return best;
  }
  /** A key played by the visitor: the hand it lies best for takes it, and changes fingers where the chord asks for others. */
  press(p, v) {
    const none = this.h.every((h) => !h.live.size); let best = null;
    for (const h of this.h) { const s = h.s, near = h.live.size || h.show > 0.3, ps = [...h.live.keys(), p].sort((a, b) => (a - b) * s), q = this.fingers(ps, s, near ? h.to[0] : null, new Map([...h.live].map(([k, n]) => [k, n.f]))); if (!q) continue;
      let c = q.c + (none ? (s * keyX(p) > 0 ? 0 : 5) : h.live.size ? 0 : 2); for (const k of this.h[1 - h.side].live.keys()) if ((k - p) * s > 0) c += 20;   // the hands don't cross
      if (c < 24 && (!best || c < best.c)) best = { h, ps, fs: q.fs, c }; }
    if (!best) return; const { h, ps, fs } = best, s = h.s, fresh = h.show < 0.05; h.live.set(p, { p, v }); ps.forEach((k, i) => { const n = h.live.get(k); n.f = fs[i]; n.w = 1; delete n.at; });
    h.to = lie([...h.live.values()], s, h.live.size > 1 ? h.to : null); for (const n of h.live.values()) n.at = n.lands;
    if (fresh) { h.P = h.to.map((q, j) => q + [0, 0.03, 0.03, 0, -0.1, 0][j]); const m = turn(h.P); h.tips = EASE.map((e) => out(h.P, m, e)); }
  }
  release(p) { for (const h of this.h) h.live.delete(p); }
}
