// Two hands made of smoke. Each finger reaches for its key by its own joints; the hand goes where its fingers need it.
import * as THREE from 'three';
import { V, clamp, lerp, smooth } from './geom.js';
import { HAND } from './handmesh.js';
import { keyX, isBlack, WHITE, LOW } from './scale.js';
import { noise } from './mats.js';
import { travel } from './action.js';

const bytes = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const J = HAND.rest.map((c) => c.map((p) => V(...p)));                  // thumb, index, middle, ring, little: joints to the tip
const SIZE = 1.10, TIP = 0.0070, REST = [0, 1.35, 2.4, 3.4, 4.35];                    // where relaxed fingers fall, in white keys from the thumb
const right = (f, up = V(0, 1, 0)) => V().crossVectors(f, up).normalize();
const basis = (f, r) => new THREE.Matrix4().makeBasis(r, V().crossVectors(r, f), f.clone().negate());

function geometry() {
  const q = new Uint16Array(bytes(HAND.v).buffer), g = new THREE.BufferGeometry(), n = q.length / 3, p = new Float32Array(n * 3);
  for (let i = 0; i < n * 3; i++) p[i] = lerp(HAND.lo[i % 3], HAND.hi[i % 3], q[i] / 65535);
  g.setAttribute('position', new THREE.BufferAttribute(p, 3)); g.setIndex(new THREE.BufferAttribute(new Uint16Array(bytes(HAND.f).buffer), 1)); g.computeVertexNormals();
  g.setAttribute('aJ', new THREE.BufferAttribute(bytes(HAND.j), 4)); g.setAttribute('aW', new THREE.BufferAttribute(bytes(HAND.w), 4, true)); return g;
}
const vert = `attribute vec4 aJ, aW; uniform mat4 uB[16]; varying vec3 vN, vP, vL;
  void main() { mat4 b = uB[int(aJ.x + .5)] * aW.x + uB[int(aJ.y + .5)] * aW.y + uB[int(aJ.z + .5)] * aW.z + uB[int(aJ.w + .5)] * aW.w;
    vec4 w = modelMatrix * (b * vec4(position, 1.)); vN = normalize(mat3(modelMatrix) * (mat3(b) * normal)); vP = w.xyz; vL = position; gl_Position = projectionMatrix * viewMatrix * w; }`;
const frag = `uniform sampler2D tNoise; uniform float uTime, uShow; uniform vec3 uLamp; varying vec3 vN, vP, vL;
  void main() { vec3 v = normalize(cameraPosition - vP), n = normalize(vN); if (dot(n, v) < 0.) n = -n;
    float rim = pow(1. - max(dot(n, v), 0.), 2.1);
    float a = texture2D(tNoise, vP.xz * 2.3 + vec2(0., uTime * .021)).r, b = texture2D(tNoise, vP.xy * 5.1 + vec2(uTime * .017, -uTime * .045)).g, wisp = smoothstep(.25, .8, a * .55 + b * .45);
    vec3 l = uLamp - vP; float d2 = dot(l, l); float lit = max(dot(n, normalize(l)) * .6 + .4, 0.) / max(d2, .3);
    float arm = 1. - smoothstep(.035, .19, vL.z + (b - .5) * .10);
    float body = (.035 + .11 * wisp + 1.15 * rim * (.55 + .75 * wisp)) * arm * uShow;
    vec3 c = mix(vec3(.62, .80, .86), vec3(1., .80, .56), clamp(lit * 1.5, 0., 1.)) * (.20 + 1.9 * lit);
    gl_FragColor = vec4(c * body, clamp(body * .95 + .20 * arm * uShow, 0., .92)); }`;

class Hand {
  constructor(geo, side, parent) {
    this.side = side; this.s = side ? 1 : -1; this.B = Array.from({ length: 16 }, () => new THREE.Matrix4());
    const uniforms = this.u = { uB: { value: this.B }, tNoise: noise, uTime: { value: 0 }, uShow: { value: 0 }, uLamp: { value: V(0.3, 2.3, 0.2) } };
    const o = { uniforms, vertexShader: vert, fragmentShader: frag, side: THREE.DoubleSide };
    this.g = new THREE.Group(); this.g.scale.set(this.s * SIZE, SIZE, SIZE); parent.add(this.g);
    const pre = new THREE.Mesh(geo, new THREE.ShaderMaterial({ ...o, fragmentShader: 'void main(){gl_FragColor=vec4(0.);}', colorWrite: false })); pre.renderOrder = 10;
    const see = new THREE.Mesh(geo, new THREE.ShaderMaterial({ ...o, transparent: true, depthWrite: false, depthFunc: THREE.LessEqualDepth, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor })); see.renderOrder = 11;
    pre.frustumCulled = see.frustumCulled = false; this.g.add(pre, see); this.meshes = [pre, see];
    this.pos = V(this.s * 0.2, 0.06, 0.15); this.tips = J.map((c, i) => V(0, 0, 0)); this.show = 0; this.live = new Map(); this.lastLive = -9; this.yaw = 0;
    this.rootLive = V(this.s * 0.22, 0.075, 0.16);
  }
  /** Fingers to where they should be: `tips` in the piano's space, the wrist at `pos`. */
  solve(roll = 0) {
    const g = this.g; g.position.copy(this.pos); g.rotation.set(0.10, this.yaw, roll * this.s, 'YXZ'); g.updateMatrix();
    const inv = g.matrix.clone().invert(); this.B[0].identity();
    for (let f = 0; f < 5; f++) { const t = this.tips[f].clone().applyMatrix4(inv); if (f === 0) this.thumb(t); else this.finger(f, t); }
  }
  finger(f, t) {
    const c = J[f], M = c[0], d = t.sub(M), [a, b, l] = [c[0].distanceTo(c[1]), c[1].distanceTo(c[2]), c[2].distanceTo(c[3])];
    const psi = clamp(Math.atan2(d.x, -d.z), -0.75, 0.95), dir = V(Math.sin(psi), 0, -Math.cos(psi)), r = right(dir), u = Math.max(0.01, d.dot(dir)), need = Math.max(0.03, Math.hypot(u, d.y)), more = Math.max(1, need / (a + b + l - 0.001)), len = need / more;   // smoke stretches where a finger would not reach
    const end = (x) => [a + b * Math.cos(x) + l * Math.cos(1.62 * x), -(b * Math.sin(x) + l * Math.sin(1.62 * x))]; let lo = 0.02, hi = 1.75;
    for (let i = 0; i < 18; i++) { const m = (lo + hi) / 2, e = end(m); if (Math.hypot(...e) > len) lo = m; else hi = m; }
    const e = end(lo), al = Math.atan2(e[1], e[0]) - Math.atan2(d.y, u); let p = M.clone(), th = al;
    const R0 = [c[0], c[1], c[2]].map((q, i) => { const w = c[i + 1].clone().sub(q).normalize(); return basis(w, right(w)); });
    [[a, 0], [b, lo], [l, 0.62 * lo]].forEach(([L, bend], i) => { th += bend; const w = dir.clone().multiplyScalar(Math.cos(th)).add(V(0, -Math.sin(th), 0));
      this.put(1 + 3 * f + i, basis(w, r).multiply(R0[i].clone().transpose()), p, c[i]); p = p.clone().addScaledVector(w, L * more); });
  }
  thumb(t) {
    const q = J[0].map((p) => p.clone()), R = [0, 1, 2].map(() => new THREE.Quaternion()), k = new THREE.Quaternion(), one = new THREE.Quaternion();
    for (let it = 0; it < 12; it++) for (const j of [1, 0, 2]) { const a = q[3].clone().sub(q[j]).normalize(), b = t.clone().sub(q[j]).normalize(); k.setFromUnitVectors(a, b).slerp(one, j === 0 ? 0.35 : j === 2 ? 0.5 : 0.1);
      for (let m = j; m < 3; m++) R[m].premultiply(k); for (let m = j + 1; m < 4; m++) q[m].sub(q[j]).applyQuaternion(k).add(q[j]); }
    const e = t.clone().sub(q[3]); this.strain = e.length() * 1000; q.forEach((p, i) => p.addScaledVector(e, [0, 0.4, 0.75, 1][i]));
    for (let j = 0; j < 3; j++) this.put(1 + j, new THREE.Matrix4().makeRotationFromQuaternion(R[j]), q[j], J[0][j]);
  }
  put(n, rot, to, from) { this.B[n].copy(rot).setPosition(0, 0, 0); const f = from.clone().applyMatrix4(this.B[n]); this.B[n].setPosition(to.x - f.x, to.y - f.y, to.z - f.z); }
}
/** Where a finger touches a key: the thumb and little finger nearer the front; among black keys the hand goes in. */
const touch = (m, f, inn) => V(keyX(m), isBlack(m) ? 0.0130 : 0, isBlack(m) ? -0.082 : inn ? (f === 0 ? -0.036 : f === 4 ? -0.044 : -0.056) : f === 0 ? -0.020 : f === 4 ? -0.026 : -0.040);
const REACH = [0.112, 0.172, 0.182, 0.176, 0.150];                       // from the wrist to a curved finger's tip

export class Hands {
  constructor(parent, action, score) {
    const g = geometry(); this.h = [new Hand(g, 0, parent), new Hand(g, 1, parent)]; this.action = action; this.score = score; this.on = true;
    // For each hand: the groups it plays, and where it has to be for each.
    this.plan = [0, 1].map((side) => { const s = side ? 1 : -1, ns = score.notes.filter((n) => n[4] === side).map(([t, d, p, v, , f]) => ({ t, d, p, v, f })), gs = [];
      for (const n of ns) { const l = gs.at(-1); if (l && n.t - l.t < 0.14 && !l.n.some((m) => m.f === n.f)) l.n.push(n); else gs.push({ t: n.t, n: [n] }); }
      for (const q of gs) { const held = ns.filter((m) => m.t < q.t && m.t + m.d > q.t + 0.15 && !q.n.some((x) => x.f === m.f)), all = [...q.n, ...held]; q.inn = all.some((n) => isBlack(n.p));
        q.end = Math.max(...q.n.map((n) => n.t + n.d)); this.root(q, all, s, q.inn); }
      return { gs, by: [0, 1, 2, 3, 4].map((f) => ns.filter((n) => n.f === f)) }; });
  }
  root(q, all, s, inn) {
    let x = 0, z = 0, w = 0; const xs = all.map((n) => keyX(n.p)), far = Math.max(...xs) - Math.min(...xs) > 0.13; for (const n of all) { const t = touch(n.p, n.f, inn), k = n.f === 0 || n.f === 4 ? (far ? 1.6 : 0.7) : far ? 0.35 : 1; x += k * (t.x - s * (REST[n.f] - 2.25) * WHITE); z += k * (t.z + REACH[n.f] - (far ? (n.f === 0 ? 0.030 : n.f === 4 ? 0.022 : 0.010) : 0)); w += k; }
    q.x = x / w; q.z = clamp(z / w, 0.065, 0.150);
  }
  update(t, playing, dt, clock, lamp) {
    const A = this.action;
    this.h.forEach((h, side) => {
      const plan = this.plan[side], s = h.s; h.u.uTime.value = clock; h.u.uLamp.value.copy(lamp);
      const live = !playing; let want = 0;
      if (!live) {
        const gs = plan.gs; let i = gs.findIndex((g) => g.t > t); if (i < 0) i = gs.length; const a = gs[i - 1], b = gs[i];
        let x, z, lift = 0;
        if (a && b) { const lead = Math.min(0.55, (b.t - a.t) * 0.6), leave = Math.max(a.t + 0.04, Math.min(b.t - lead, a.end - 0.05)), k = smooth(leave, b.t - 0.045, t), far = Math.abs(b.x - a.x); x = lerp(a.x, b.x, k); z = lerp(a.z, b.z, k); lift = Math.sin(Math.PI * k) * Math.min(0.045, 0.006 + far * 0.13); }
        else if (b) { const k = smooth(b.t - 2.2, b.t - 0.25, t); x = lerp(b.x + s * 0.06, b.x, k); z = lerp(b.z + 0.10, b.z, k); lift = (1 - k) * 0.07; }
        else { const k = smooth(a.end - 0.2, a.end + 2.2, t); x = a.x; z = a.z + k * 0.12; lift = k * 0.09; }
        want = b ? smooth(gs[0].t - 2.6, gs[0].t - 0.9, t) : 1 - smooth(a.end + 0.3, a.end + 2.6, t);
        // The wrist gives with the weight of a chord.
        let weight = 0; for (const f of plan.by) for (const n of f) if (t > n.t - 0.05 && t < n.t + 0.5) weight += (n.v / 127) * Math.exp(-(Math.max(0, t - n.t)) * 7) * 0.4;
        h.pos.set(x, 0.050 + lift - 0.009 * Math.min(1, weight), z);
        h.yaw = clamp((x - s * 0.20) * -0.55, -0.5, 0.5); h.rootLive.copy(h.pos);
        for (let f = 0; f < 5; f++) {
          const list = plan.by[f], base = this.hover(h, f, s); let cur = null, w = 0;
          for (const n of list) { if (n.t - 0.24 > t) break; const on = smooth(n.t - 0.24, n.t - Math.min(0.07, travel(n.v)) - 0.015, t), off = 1 - smooth(n.t + n.d + 0.01, n.t + n.d + 0.13, t), k = Math.min(on, off); if (k > w || t >= n.t && t < n.t + n.d) { w = k; cur = n; } }
          if (cur) { const g = gs.find((g) => g.n.includes(cur)), p = touch(cur.p, f, g.inn), up = t < cur.t ? 0.020 * (1 - smooth(cur.t - travel(cur.v) - 0.06, cur.t - travel(cur.v), t)) : 0; p.y += TIP + up - this.dip(cur.p, p.z); base.lerp(p, w); }
          h.tips[f].copy(base);
        }
      } else {
        const list = [...h.live.values()]; if (list.length) { const q = {}; this.root(q, list, s, list.some((n) => isBlack(n.p))); h.rootLive.set(q.x, 0.050, q.z); h.lastLive = clock; }
        want = clock - h.lastLive < 1.6 ? 1 : 0; h.pos.lerp(h.rootLive, 1 - Math.exp(-dt * 26)); h.yaw = clamp((h.pos.x - s * 0.20) * -0.55, -0.5, 0.5);
        for (let f = 0; f < 5; f++) { const n = list.find((n) => n.f === f), p = this.hover(h, f, s); if (n) { const q = touch(n.p, f, list.some((m) => isBlack(m.p))); q.y += TIP - this.dip(n.p, q.z); p.copy(q); } h.tips[f].lerp(p, 1 - Math.exp(-dt * (n ? 55 : 16))); }
      }
      h.show += ((this.on ? want : 0) - h.show) * (1 - Math.exp(-dt * (live ? 7 : 5))); h.u.uShow.value = h.show; h.g.visible = h.show > 0.01; h.solve(side ? -0.04 : -0.04);
    });
  }
  dip(p, z) { return Math.max(0, this.action.keys[p - LOW].d * (z + 0.30) / 0.30); }
  hover(h, f, s) { return V(h.pos.x + s * (REST[f] - 2.25) * WHITE * 0.94, h.pos.y - 0.050 + (f ? 0.021 : 0.017) + TIP, h.pos.z - REACH[f] + 0.006); }
  /** A key played by the visitor: the nearer hand takes it with the finger that fits. */
  press(p, v) {
    const x = keyX(p), side = this.h[0].live.size + this.h[1].live.size === 0 ? (x > 0 ? 1 : 0) : Math.abs(x - this.h[1].rootLive.x) < Math.abs(x - this.h[0].rootLive.x) ? 1 : 0, h = this.h[side]; if (h.live.size >= 5) return;
    const s = h.s, used = new Set([...h.live.values()].map((n) => n.f)); let best = null;
    const near = h.lastLive > -5 && Math.abs(x - h.rootLive.x) < 0.10; for (let f = 0; f < 5; f++) { if (used.has(f)) continue; const off = near || h.live.size ? Math.abs(h.rootLive.x + s * (REST[f] - 2.25) * WHITE - x) : Math.abs(f - 2) * 0.01; const c = off + (f === 0 && isBlack(p) ? 0.02 : 0); let ok = true; for (const n of h.live.values()) if ((n.p - p) * s * (n.f - f) < 0) ok = false; if (ok && (!best || c < best.c)) best = { f, c }; }
    if (best) h.live.set(p, { p, v, f: best.f });
  }
  release(p) { for (const h of this.h) h.live.delete(p); }
}
