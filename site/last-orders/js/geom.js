// Small helpers for building things by hand. Metres, y up.
import * as THREE from 'three';
import { mergeGeometries, toCreasedNormals } from 'three/addons/utils/BufferGeometryUtils.js';
export { mergeGeometries };
export const V = (x, y, z) => new THREE.Vector3(x, y, z);
export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const lerp = (a, b, t) => a + (b - a) * t;
export const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
/** A line through points [[at, value], ...]. */
export function curve(points, k) {
  if (k <= points[0][0]) return points[0][1];
  for (let i = 1; i < points.length; i++) {
    const [a, y] = points[i - 1], [b, z] = points[i];
    if (k <= b) return lerp(y, z, (k - a) / (b - a));
  }
  return points.at(-1)[1];
}
/** A repeatable source of chance, so that the room is the same room every night. */
export function chance(seed) {
  let s = seed >>> 0;
  return () => { s = (s + 0x6D2B79F5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const plain = (g) => { const n = g.index ? g.toNonIndexed() : g; for (const k of Object.keys(n.attributes)) if (!['position', 'normal', 'uv'].includes(k)) n.deleteAttribute(k); return n; };
export const join = (list) => mergeGeometries(list.map(plain));
export const crease = (g, deg = 32) => toCreasedNormals(g, deg * Math.PI / 180);

/** A box with rounded edges, its centre at 0. */
export function rbox(w, h, d, r = 0.002, seg = 2) {
  r = Math.min(r, w / 2.01, h / 2.01, d / 2.01);
  const s = new THREE.Shape(), a = w / 2 - r, b = h / 2 - r;
  s.moveTo(-a, -b); s.lineTo(a, -b); s.lineTo(a, b); s.lineTo(-a, b); s.closePath();
  const g = new THREE.ExtrudeGeometry(s, { depth: d - 2 * r, bevelEnabled: true, bevelSize: r, bevelThickness: r, bevelSegments: seg, steps: 1 });
  g.translate(0, 0, -(d - 2 * r) / 2);
  return crease(g, 40);
}
export const box = (w, h, d) => new THREE.BoxGeometry(w, h, d);
export const cyl = (r0, r1, h, n = 20) => new THREE.CylinderGeometry(r1, r0, h, n);
export const lathe = (pts, n = 48) => new THREE.LatheGeometry(pts.map(([x, y]) => new THREE.Vector2(x, y)), n);
/** A lathe whose sharp corners stay sharp. */
export const turned = (pts, n = 48, deg = 30) => crease(lathe(pts, n), deg);
export const tube = (pts, r, n = 60, s = 8, closed = false) =>
  new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts.map((p) => (p.isVector3 ? p : V(...p))), closed), n, r, s, closed);
/** Moves, turns and scales a geometry in place. */
export function at(g, x = 0, y = 0, z = 0, rx = 0, ry = 0, rz = 0, s = 1) {
  g.applyMatrix4(new THREE.Matrix4().compose(V(x, y, z), new THREE.Quaternion().setFromEuler(new THREE.Euler(rx, ry, rz)), typeof s === 'number' ? V(s, s, s) : V(...s)));
  return g;
}
/** A part of the action: its side view, points [z, y], cut from wood `w` wide along x. */
export function part(pts, w, bevel = 0.0006) {
  const s = new THREE.Shape(); pts.forEach(([z, y], i) => (i ? s.lineTo(z, y) : s.moveTo(z, y))); s.closePath();
  const b = Math.min(bevel, w / 4);
  const g = new THREE.ExtrudeGeometry(s, { depth: w - 2 * b, bevelEnabled: b > 0, bevelSize: b, bevelOffset: -b, bevelThickness: b, bevelSegments: 1, curveSegments: 10 });
  g.translate(0, 0, -(w - 2 * b) / 2); g.rotateY(-Math.PI / 2);
  return crease(g, 28);
}
/** The same side view, smooth (felt, turned heads), through the points as a closed curve. */
export function soft(pts, w, bevel = 0.001, n = 48) {
  const c = new THREE.CatmullRomCurve3(pts.map(([z, y]) => V(z, y, 0)), true).getPoints(n);
  c.pop(); return part(c.map((p) => [p.x, p.y]), w, bevel);
}
/** A flat plate seen from above: a Shape in (x, z), `h` thick, its top at y. */
export function slab(shape, h, y, bevel = 0.001, curveSegments = 24, segs = 2) {
  const g = new THREE.ExtrudeGeometry(shape, { depth: h - 2 * bevel, bevelEnabled: bevel > 0, bevelSize: bevel, bevelOffset: -bevel, bevelThickness: bevel, bevelSegments: segs, curveSegments });
  g.rotateX(Math.PI / 2); g.translate(0, y - bevel, 0);   // (x, z) stays; the depth goes down
  return crease(g, 32);
}
export const flat = (pts) => { const s = new THREE.Shape(); pts.forEach(([x, z], i) => (i ? s.lineTo(x, z) : s.moveTo(x, z))); s.closePath(); return s; };
export const hole = (pts) => { const s = new THREE.Path(); pts.forEach(([x, z], i) => (i ? s.lineTo(x, z) : s.moveTo(x, z))); s.closePath(); return s; };
/** A profile [[out, y], ...] (closed) drawn along a path [[x, z], ...] on the floor plan; out is to the path's right. */
export function sweep(path, profile, { closed = false, caps = true } = {}) {
  const n = path.length, m = profile.length, pos = [], idx = [];
  const nor = path.map((p, i) => {
    const a = path[closed ? (i + n - 1) % n : Math.max(0, i - 1)], b = path[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
    const dx = b[0] - a[0], dz = b[1] - a[1], l = Math.hypot(dx, dz) || 1; return [-dz / l, dx / l];
  });
  path.forEach((p, i) => profile.forEach(([o, y]) => pos.push(p[0] + nor[i][0] * o, y, p[1] + nor[i][1] * o)));
  for (let i = 0; i < (closed ? n : n - 1); i++) for (let j = 0; j < m; j++) {
    const a = i * m + j, b = i * m + (j + 1) % m, c = ((i + 1) % n) * m + j, d = ((i + 1) % n) * m + (j + 1) % m;
    idx.push(a, c, b, b, c, d);
  }
  if (!closed && caps) {
    const tri = THREE.ShapeUtils.triangulateShape(profile.map(([o, y]) => new THREE.Vector2(o, y)), []);
    for (const [a, b, c] of tri) { idx.push(a, b, c); idx.push((n - 1) * m + a, (n - 1) * m + c, (n - 1) * m + b); }
  }
  let g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(idx);
  // The winding follows the profile's direction; turn it out if the volume is negative.
  const P = pos; let vol = 0;
  for (let i = 0; i < idx.length; i += 3) { const [a, b, c] = [idx[i] * 3, idx[i + 1] * 3, idx[i + 2] * 3];
    vol += P[a] * (P[b + 1] * P[c + 2] - P[b + 2] * P[c + 1]) - P[a + 1] * (P[b] * P[c + 2] - P[b + 2] * P[c]) + P[a + 2] * (P[b] * P[c + 1] - P[b + 1] * P[c]); }
  if (vol < 0) { for (let i = 0; i < idx.length; i += 3) [idx[i + 1], idx[i + 2]] = [idx[i + 2], idx[i + 1]]; g.setIndex(idx); }
  g = crease(g, 30);
  const q = g.attributes.position, uv = new Float32Array(q.count * 2);
  for (let i = 0; i < q.count; i++) { uv[2 * i] = q.getX(i) + q.getZ(i); uv[2 * i + 1] = q.getY(i); }
  g.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); return g;
}
/** A round-cornered rectangle as a profile. */
export function rounded(x0, y0, x1, y1, r = 0.002, n = 3) {
  const out = []; const c = [[x1 - r, y0 + r, -Math.PI / 2], [x1 - r, y1 - r, 0], [x0 + r, y1 - r, Math.PI / 2], [x0 + r, y0 + r, Math.PI]];
  for (const [cx, cy, a] of c) for (let i = 0; i <= n; i++) { const t = a + (i / n) * Math.PI / 2; out.push([cx + r * Math.cos(t), cy + r * Math.sin(t)]); }
  return out;
}
/** Pushes the points of a geometry about by `f(v)`, and gives it new normals. */
export function bend(g, f, deg = 60) {
  const p = g.attributes.position, v = V(0, 0, 0);
  for (let i = 0; i < p.count; i++) { v.fromBufferAttribute(p, i); f(v); p.setXYZ(i, v.x, v.y, v.z); }
  return crease(g, deg);
}
export function many(geo, mat, n, each, shadow = true) {
  const m = new THREE.InstancedMesh(geo, mat, n), M = new THREE.Matrix4();
  for (let i = 0; i < n; i++) { M.identity(); each(i, M, m); m.setMatrixAt(i, M); }
  m.castShadow = m.receiveShadow = shadow; m.frustumCulled = false; return m;
}
