// The grand itself: rim, lid, plate, soundboard, bridges, pins, 227 wires, legs, lyre and pedals.
import * as THREE from 'three';
import { V, box, rbox, cyl, turned, tube, at, part, slab, flat, hole, sweep, rounded, many, join, chance, clamp, lerp, crease } from './geom.js';
import { grit, std, canvas, woodTex, spruceTex } from './mats.js';
import { COURSES, KEYS, SY, STRIKE, isBlack, LOW } from './scale.js';

const bez = (a, b, c, d, n) => Array.from({ length: n + 1 }, (_, i) => { const t = i / n, u = 1 - t; return [0, 1].map((k) => u ** 3 * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t ** 3 * d[k]); });
const line = (a, b, n) => Array.from({ length: n + 1 }, (_, i) => [lerp(a[0], b[0], i / n), lerp(a[1], b[1], i / n)]);
/** The outside of the case from its right front corner round the tail to the left front corner. */
export function outline(front = -0.17) {
  return [...line([0.785, front], [0.785, -0.62], 6), ...bez([0.785, -0.62], [0.785, -1.22], [0.09, -1.30], [0.045, -2.05], 40).slice(1),
    ...bez([0.045, -2.05], [0.01, -2.55], [-0.16, -2.70], [-0.42, -2.70], 18).slice(1), ...bez([-0.42, -2.70], [-0.68, -2.70], [-0.785, -2.62], [-0.785, -2.36], 14).slice(1),
    ...line([-0.785, -2.36], [-0.785, front], 12).slice(1)];
}
export function offset(path, d) {
  return path.map((p, i) => { const a = path[Math.max(0, i - 1)], b = path[Math.min(path.length - 1, i + 1)], dx = b[0] - a[0], dz = b[1] - a[1], l = Math.hypot(dx, dz); return [p[0] - dz / l * d, p[1] + dx / l * d]; });
}
export const RIM_TOP = 0.235, RIM_LOW = -0.15, FLOOR = -0.735;
const BOARD = 0.103;

export function buildPiano(q) {
  const P = new THREE.Group(), R = chance(5), cut = [];
  const add = (g, m, o = P) => { const x = new THREE.Mesh(g, m); x.castShadow = x.receiveShadow = true; o.add(x); return x; };
  const keep = (m) => { cut.push(m); return m; };
  const MAPLE = '#8a5d33';
  const M = P.userData.mats = {
    ebony: keep(grit(std('#060505', 0.11, 0, { envMapIntensity: 1.25 }), { scale: 1.3, smear: 0.16, scratch: 0.35, dust: 0.22, end: MAPLE })),
    lid: keep(grit(std('#060505', 0.09, 0, { envMapIntensity: 1.3 }), { scale: 1.1, smear: 0.13, scratch: 0.3, dust: 0.30, end: MAPLE })),
    inner: keep(grit(std('#ffffff', 0.32, 0, { map: woodTex('#6d3a1c', '#2c1308', { seed: 21 }) }), { scale: 2, smear: 0.2, stain: 0.35, end: MAPLE })),
    plate: keep(grit(std('#a87a30', 0.38, 0.92), { scale: 3, smear: 0.26, stain: 0.45, dust: 0.22, bump: 0.0004, end: '#3a3532' })),
    board: keep(grit(std('#ffffff', 0.34, 0, { map: spruceTex() }), { scale: 2.2, smear: 0.2, stain: 0.35, dust: 0.65, end: '#b98544' })),
    maple: keep(grit(std('#a06f3d', 0.5), { scale: 9, smear: 0.2, stain: 0.4, end: MAPLE })),
    graphite: keep(grit(std('#2a2522', 0.55, 0.2), { scale: 9, end: MAPLE })),
    steel: keep(grit(std('#a7a9ab', 0.30, 1), { scale: 20, smear: 0.3, stain: 0.3 })),
    blued: keep(grit(std('#5c6470', 0.34, 1), { scale: 40, smear: 0.3, stain: 0.5 })),
    brass: keep(grit(std('#b08a45', 0.26, 1), { scale: 14, smear: 0.45, stain: 0.55, scratch: 0.4 })),
    red: keep(grit(std('#6d1512', 0.98), { scale: 14, stain: 0.45, dust: 0.3, end: '#6d1512' })),
    raw: keep(grit(std('#ffffff', 0.6, 0, { map: woodTex('#a77443', '#5b3416', { seed: 5 }) }), { scale: 3, stain: 0.3, end: MAPLE })),
  };
  M.inner.map.repeat.set(1.2, 2); M.board.map.repeat.set(0.7, 0.7); M.board.map.rotation = 0.72;

  // The rim, bent from one piece; then the arms beside the keys.
  const out = outline(), rim = rounded(-0.034, RIM_LOW, 0, RIM_TOP, 0.003);
  add(sweep(out, rim), M.ebony);
  add(sweep(offset(out, -0.0345).slice(2, -1), rounded(-0.002, 0.10, 0, RIM_TOP - 0.004, 0.0008, 1)), M.inner);
  const arm0 = [[-0.175, RIM_LOW], [0.03, RIM_LOW], [0.052, RIM_LOW + 0.012], [0.058, -0.09], [0.058, 0.02], [0.050, 0.042], [0.030, 0.052], [-0.055, 0.056], [-0.085, 0.066], [-0.108, 0.092], [-0.124, 0.140], [-0.136, 0.190], [-0.150, 0.222], [-0.168, RIM_TOP - 0.0015], [-0.185, RIM_TOP]];
  const arm = [[-0.185, RIM_LOW], ...arm0.slice(1, 3), ...new THREE.CatmullRomCurve3(arm0.slice(3).map(([z, y]) => V(z, y, 0)), false, 'centripetal').getPoints(70).map((p) => [p.x, p.y])];
  for (const s of [-1, 1]) {
    add(at(part(arm, 0.036, 0.003), s * 0.767), M.ebony);
    add(at(rbox(0.132, 0.062, 0.178, 0.004), s * 0.6835, -0.013, -0.066), M.ebony);          // the block beside the last key
  }
  add(at(rbox(1.50, 0.046, 0.022, 0.003), 0, -0.0275, 0.026), M.ebony);                         // key slip
  add(at(box(1.50, 0.04, 0.63), 0, -0.067, -0.305), M.raw);                                      // key bed
  add(at(rbox(1.50, 0.05, 0.03, 0.003), 0, -0.095, 0.02), M.ebony);
  add(at(rbox(1.50, 0.115, 0.022, 0.003), 0, 0.177, -0.187), M.ebony);                          // stretcher
  const fall = add(part([[-0.158, 0.010], [-0.156, 0.012], [-0.160, 0.05], [-0.166, 0.10], [-0.170, 0.135], [-0.168, 0.150], [-0.160, 0.158], [-0.158, 0.166], [-0.166, 0.172], [-0.176, 0.170], [-0.176, 0.010]], 1.236, 0.001), M.ebony);
  fall.name = 'fallboard';
  add(at(rbox(1.232, 0.007, 0.006, 0.002), 0, 0.0055, -0.1535), M.red);
  for (const s of [-1, 1]) add(at(cyl(0.006, 0.006, 0.012, 16), s * 0.619, 0.03, -0.150, 0, 0, Math.PI / 2), M.brass);

  // The board under the strings, its ribs and the beams below.
  const inn = offset(out, -0.034);
  const bShape = flat(inn.filter(([, z]) => z < -0.50)); add(slab(bShape, 0.009, BOARD, 0, 12, 1), M.board);
  const ins = (z) => { const xs = []; for (let i = 1; i < inn.length; i++) { const [a, b] = [inn[i - 1], inn[i]]; if ((a[1] - z) * (b[1] - z) <= 0 && a[1] !== b[1]) xs.push(lerp(a[0], b[0], (z - a[1]) / (b[1] - a[1]))); } return [Math.min(...xs), Math.max(...xs)]; };
  for (let i = 0; i < 13; i++) { const z = -0.72 - i * 0.145, [a, b] = ins(z), [c, d] = ins(Math.max(-2.62, z - 0.16)); const x0 = a + 0.02, x1 = Math.max(x0 + 0.2, Math.min(b, d) - 0.03);
    add(at(box(x1 - x0, 0.022, 0.024), (x0 + x1) / 2, BOARD - 0.02, z, 0, 0.12), M.raw); }
  for (const [x, z, w, r] of [[-0.42, -1.4, 2.1, 0.02], [0.0, -1.2, 1.35, 0.03], [0.36, -0.95, 0.75, 0.05]]) add(at(rbox(0.075, 0.085, w, 0.004), x, -0.075, z, 0, r), M.raw);
  add(at(rbox(1.48, 0.11, 0.09, 0.004), 0, -0.07, -0.67), M.raw);

  // The wires. Each: from its tuning pin over the agraffe, past the hammer to the bridge, through its two pins, to the hitch.
  const seg = [], pins = [], bpins = [], hitches = [], agraffes = [];
  for (const c of COURSES) c.sides.forEach((s, w) => {
    const agr = c.along(c.front, s), b1 = c.along(c.back, s), side = s + 0.0045, b2 = c.along(c.back + 0.024, side), hx = c.along(c.back + 0.024 + c.hitch + (w % 2) * 0.012, side);
    hx[1] = SY - 0.004 + (c.bass ? 0.022 : 0);
    const row = c.wires === 1 ? (c.m % 2) * 1.3 : w, pin = [c.x + s * 2.1 + (c.wires === 1 ? 0 : (w - 1) * 0.002), SY + 0.010, agr[2] + 0.030 + row * 0.019 + (c.m % 2) * 0.006];
    pins.push(pin); hitches.push(hx); agraffes.push([...agr, c.m]); bpins.push([...b1, 1], [...b2, -1]);
    const far = (a, x) => { const d = V(...x).sub(V(...a)).normalize(); return d; };
    const pinSide = [pin[0] + 0.0035, pin[1], pin[2]];
    seg.push([pinSide, agr, c.core / 2, c.m, 0, 0], [agr, b1, c.outer / 2, c.m, 1, c.bass ? 1 : 0], [b1, b2, c.core / 2, c.m, 0, 0], [b2, hx, c.core / 2, c.m, 0, 0]);
  });
  P.userData.strings = buildStrings(P, seg, cut, q);

  // Bridges: the long one, and the bass one that stands behind it.
  const bridge = (list, w, low) => { const path = list.map((c) => { const [x, , z] = c.along(c.back + 0.012, 0); return [x, z]; });
    const e = (a, b, d) => { const l = Math.hypot(a[0] - b[0], a[1] - b[1]); return [a[0] + (a[0] - b[0]) / l * d, a[1] + (a[1] - b[1]) / l * d]; };
    path.unshift(e(path[0], path[1], 0.03)); path.push(e(path.at(-1), path.at(-2), 0.03));
    const top = list[0].along(list[0].back)[1] - 0.001; add(sweep(path, rounded(-w / 2, BOARD - 0.001, w / 2, top - 0.004, 0.002, 2)), M.maple); add(sweep(path, rounded(-w / 2 + 0.001, top - 0.0045, w / 2 - 0.001, top, 0.001, 1)), M.graphite); };
  bridge(COURSES.slice(27), 0.034); bridge(COURSES.slice(0, 27), 0.036);
  const bpin = cyl(0.0011, 0.0011, 0.010, 6);
  P.add(many(bpin, M.steel, bpins.length, (i, m) => { const [x, y, z, s] = bpins[i]; m.makeRotationZ(0.3 * s).setPosition(x + 0.0016 * s, y + 0.002, z); }));

  // The plate: one casting with two openings, struts between the sections, and holes to lighten it.
  const inP = offset(out, -0.040).filter(([, z]) => z <= -0.21), agrLine = [];
  for (const c of COURSES) agrLine.push([c.x, c.along(c.front)[2] - 0.010]);
  const hit = (c, d) => { const p = c.along(c.back + 0.024 + c.hitch + d, 0); return [p[0], p[2]]; };
  const T = COURSES.slice(27), B = COURSES.slice(0, 27);
  const plate = flat([[0.742, -0.205], ...inP, [-0.742, -0.205]]);
  const treb = T.map((c) => hit(c, -0.026)), first = treb[0];
  plate.holes.push(hole([...agrLine.map(([x, z]) => [x, z]), [0.66, agrLine.at(-1)[1] - 0.002], [0.672, -0.60], ...treb.slice().reverse(), [first[0] - 0.10, first[1] - 0.10], [-0.70, -1.95], [-0.705, -0.45], [-0.66, agrLine[0][1]]]));
  const bh = B.map((c) => hit(c, -0.030)), bf = B.map((c) => { const p = c.along(c.back - 0.10, 0); return [p[0], p[2]]; });
  bf[0][0] -= 0.12; bh[0][0] -= 0.08; plate.holes.push(hole([...bf, [bf.at(-1)[0] + 0.05, bf.at(-1)[1]], [bh.at(-1)[0] + 0.03, bh.at(-1)[1]], ...bh.slice().reverse()]));
  const ring = (x, z, r) => { const h = new THREE.Path(); h.absarc(x, z, r, 0, Math.PI * 2); plate.holes.push(h); return [x, z, r]; };
  const rings = [ring(-0.19, -2.53, 0.055), ring(-0.42, -2.56, 0.062), ring(-0.62, -2.43, 0.050), ring(0.605, -0.785, 0.026), ring(0.50, -0.925, 0.032)].slice(0, 5);
  add(slab(plate, 0.013, SY - 0.012, 0.0025, 40, 3), M.plate);
  for (const [x, z, r] of rings) add(at(new THREE.TorusGeometry(r + 0.004, 0.005, 10, 48), x, SY - 0.012, z, Math.PI / 2), M.plate);
  add(sweep(offset(inP, -0.012), rounded(-0.012, SY - 0.02, 0.0, SY + 0.004, 0.004)), M.plate);
  // Struts stand on edge between the sections, from the pin field to the rear.
  const strut = (a, b, y0, y1, w = 0.017) => add(sweep([a, [lerp(a[0], b[0], .5), lerp(a[1], b[1], .5)], b], [[-w / 2, y0], [w / 2, y0], [w * 0.32, y1 - 0.006], [w * 0.2, y1], [-w * 0.2, y1], [-w * 0.32, y1 - 0.006]]), M.plate);
  const between = (i, d) => { const a = COURSES[i], b = COURSES[i + 1]; const p = a.along(d(a)), r = b.along(d(b)); return [(p[0] + r[0]) / 2, (p[2] + r[2]) / 2]; };
  for (const i of [45, 66]) strut(between(i, (c) => c.front - 0.10), between(i, (c) => c.back + c.hitch + 0.06), SY - 0.02, SY + 0.040);
  strut([-0.247, -0.30], [T[0].along(1.36)[0] + 0.012, T[0].along(1.36)[2]], SY - 0.045, SY - 0.010, 0.020);
  strut([-0.690, -0.24], [-0.690, -2.30], SY - 0.02, SY + 0.036, 0.02); strut([0.672, -0.30], [0.690, -0.86], SY - 0.02, SY + 0.036, 0.018);
  // Capo bar over the two top sections, agraffes under the rest.
  for (const [a, b] of [[46, 66], [67, 87]]) add(sweep(COURSES.slice(a, b + 1).map((c) => [c.x, c.along(c.front)[2] + 0.002]), [[-0.011, SY + 0.0012], [0, SY + 0.0006], [0.011, SY + 0.0012], [0.013, SY + 0.012], [0.008, SY + 0.024], [-0.008, SY + 0.024], [-0.013, SY + 0.012]]), M.plate);
  const agrs = COURSES.slice(0, 46);
  P.add(many(join([at(cyl(0.0052, 0.0052, 0.014, 14), 0, -0.006), at(rbox(0.0095, 0.011, 0.006, 0.0015), 0, 0.0045)]), M.brass, agrs.length, (i, m) => { const c = agrs[i], p = c.along(c.front); m.makeRotationY(-c.a).setPosition(p[0], p[1] - 0.001, p[2]); }));
  P.add(many(cyl(0.0022, 0.0019, 0.016, 8), M.steel, hitches.length, (i, m) => { const [x, y, z] = hitches[i]; m.makeRotationX(0.25).setPosition(x, y - 0.002, z); }));
  // Tuning pins, blued steel, the squared heads never quite in line.
  const pin = join([at(cyl(0.0034, 0.0034, 0.030, 12), 0, 0.002), at(cyl(0.0033, 0.0026, 0.013, 4), 0, 0.0235), at(new THREE.TorusGeometry(0.0040, 0.0006, 5, 16), 0, -0.0005, 0, Math.PI / 2), at(new THREE.TorusGeometry(0.0040, 0.0006, 5, 16), 0, 0.0009, 0, Math.PI / 2), at(new THREE.TorusGeometry(0.0040, 0.0006, 5, 16), 0, 0.0023, 0, Math.PI / 2)]);
  P.add(many(pin, M.blued, pins.length, (i, m) => { m.makeRotationY(R() * 6.28).setPosition(...pins[i]); m.premultiply(new THREE.Matrix4()); }));
  add(slab(flat([...COURSES.map((c) => [c.x, c.along(c.front)[2] + 0.024]), ...COURSES.map((c) => [c.x, c.along(c.front)[2] + 0.009]).reverse()]), 0.007, SY - 0.004, 0.001, 4, 1), M.red);
  add(slab(flat([...COURSES.slice(27).map((c) => hit(c, -0.012)), ...COURSES.slice(27).map((c) => hit(c, -0.045)).reverse()]), 0.006, SY - 0.006, 0.001, 4, 1), M.red);
  // Pin block, seen when the piano is cut open; plate screws; the maker's name cast in the plate.
  add(slab(flat([[0.74, -0.215], [0.74, -0.49], ...COURSES.map((c) => [c.x, c.along(c.front)[2] + 0.004]).reverse(), [-0.74, -0.27], [-0.74, -0.215]]), 0.019, SY - 0.0255, 0, 4, 1), M.raw);
  const scr = []; for (let i = 0; i < 26; i++) { const p = offset(inP, -0.026)[Math.floor(3 + i * (inP.length - 6) / 26)]; scr.push(p); }
  P.add(many(turned([[0, 0.006], [0.005, 0.0055], [0.0085, 0.002], [0.009, 0], [0, 0]], 16), M.steel, scr.length, (i, m) => m.makeTranslation(scr[i][0], SY - 0.012, scr[i][1])));
  const cast = canvas(1024, 256, (g, w, h) => { g.clearRect(0, 0, w, h); g.fillStyle = '#1b130a'; g.textAlign = 'center'; g.font = '600 92px Georgia, serif'; g.fillText('MOODY BEER STUDIOS', w / 2, 110); g.font = 'italic 54px Georgia, serif'; g.fillText('227 strings · 88 hammers', w / 2, 196); });
  add(at(new THREE.PlaneGeometry(0.40, 0.10), -0.40, SY - 0.0113, -2.455, -Math.PI / 2, 0, 0), std('#fff', 0.7, 0.3, { map: cast, transparent: true, polygonOffset: true, polygonOffsetFactor: -2 })).castShadow = false;
  // The name on the fallboard, brass laid into the lacquer.
  const name = canvas(1024, 256, (g, w, h) => { g.fillStyle = '#fff'; g.textAlign = 'center'; g.font = '500 150px "Playfair Display", Didot, Georgia, serif'; g.fillText('Moody', w / 2, 170); });
  const decal = add(at(new THREE.PlaneGeometry(0.22, 0.055), 0, 0.098, -0.1628, -0.112), keep(std('#c9a052', 0.3, 0.9, { alphaMap: name, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4 }))); decal.castShadow = false; decal.renderOrder = 6;

  // Lid: the front leaf folded back on the rest, up on its long prop.
  const lid = new THREE.Group(); lid.position.set(-0.792, RIM_TOP + 0.004, 0); lid.rotation.z = 0.62; P.add(lid);
  const over = offset(outline(-0.30), 0.010).filter(([, z]) => z <= -0.575).map(([x, z]) => [x + 0.792, z]);
  add(slab(flat([[over[0][0], -0.575], ...over, [0.003, -0.575]]), 0.019, 0.019, 0.003), M.lid, lid);
  add(at(rbox(1.575, 0.018, 0.405, 0.003), 0.795, 0.0295, -0.785), M.lid, lid);
  add(at(cyl(0.0035, 0.0035, 1.56, 10), 0.79, 0.020, -0.574, 0, 0, Math.PI / 2), M.brass, lid);
  for (const z of [-0.75, -1.45, -2.15]) { add(at(rbox(0.06, 0.004, 0.09, 0.001), 0.03, -0.001, z), M.brass, lid); add(at(cyl(0.005, 0.005, 0.09, 12), -0.793, RIM_TOP + 0.002, z, Math.PI / 2), M.brass); }
  const r = 1.27, foot = V(0.742, RIM_TOP - 0.02, -0.80), head = V(-0.792 + r * Math.cos(0.62), RIM_TOP + 0.004 + r * Math.sin(0.62), -0.86), d = head.clone().sub(foot), pr = add(turned([[0, 0], [0.008, 0], [0.009, 0.02], [0.013, d.length() * 0.45], [0.009, d.length() - 0.03], [0.006, d.length()], [0, d.length()]], 20), M.ebony);
  pr.position.copy(foot); pr.quaternion.setFromUnitVectors(V(0, 1, 0), d.normalize());
  add(at(rbox(0.05, 0.014, 0.05, 0.004), r, -0.006, -0.86), M.ebony, lid);
  P.userData.lid = lid; P.userData.prop = pr;

  // The music desk on its tray.
  const desk = new THREE.Group(); P.add(desk); P.userData.desk = desk;
  add(at(rbox(1.445, 0.014, 0.275, 0.003), 0, RIM_TOP - 0.004, -0.338), M.ebony, desk);
  const dk = new THREE.Shape(); dk.moveTo(-0.37, 0); dk.lineTo(0.37, 0); dk.lineTo(0.37, 0.19); dk.bezierCurveTo(0.30, 0.20, 0.26, 0.245, 0.14, 0.245); dk.lineTo(-0.14, 0.245); dk.bezierCurveTo(-0.26, 0.245, -0.30, 0.20, -0.37, 0.19); dk.closePath();
  add(at(crease(new THREE.ExtrudeGeometry(dk, { depth: 0.008, bevelEnabled: true, bevelSize: 0.002, bevelThickness: 0.002, bevelSegments: 2, curveSegments: 16 }), 30), 0, RIM_TOP + 0.010, -0.300, -0.33), M.ebony, desk);
  add(at(rbox(0.74, 0.010, 0.034, 0.003), 0, RIM_TOP + 0.009, -0.276), M.ebony, desk); add(at(rbox(0.74, 0.010, 0.006, 0.002), 0, RIM_TOP + 0.017, -0.262), M.ebony, desk);

  // Three legs with their casters.
  const leg = turned([[0.030, 0], [0.034, 0.02], [0.030, 0.05], [0.034, 0.07], [0.052, 0.38], [0.060, 0.44], [0.052, 0.47], [0.066, 0.49], [0.066, 0.515], [0, 0.515]], 6, 20);
  const caster = join([at(cyl(0.024, 0.032, 0.03, 24), 0, 0.075), at(rbox(0.012, 0.055, 0.03, 0.003), 0.021, 0.045, 0), at(rbox(0.012, 0.055, 0.03, 0.003), -0.021, 0.045, 0), at(cyl(0.034, 0.034, 0.026, 28), 0, 0.034, 0, 0, 0, Math.PI / 2)]);
  for (const [x, z] of [[-0.655, -0.20], [0.655, -0.20], [-0.36, -2.32]]) { add(at(leg.clone(), x, FLOOR + 0.082, z, 0, 0.52), M.ebony); add(at(caster.clone(), x, FLOOR, z, 0, x), M.brass); add(at(rbox(0.17, 0.02, 0.17, 0.004), x, RIM_LOW + 0.005, z), M.ebony); }

  // The lyre and its three pedals.
  const Ly = new THREE.Group(); P.add(Ly); const lz = -0.20, by = FLOOR + 0.055;
  add(at(rbox(0.29, 0.066, 0.13, 0.006), 0, by + 0.02, lz), M.ebony, Ly); add(at(rbox(0.25, 0.03, 0.12, 0.004), 0, RIM_LOW + 0.05, lz), M.ebony, Ly);
  for (const s of [-1, 1]) {
    const pts = [[0.095, by + 0.05], [0.115, by + 0.12], [0.120, by + 0.20], [0.085, by + 0.30], [0.060, by + 0.38], [0.062, by + 0.45], [0.088, RIM_LOW + 0.04]].map(([x, y]) => V(s * x, y, lz));
    const c = new THREE.CatmullRomCurve3(pts), sh = new THREE.Shape(); sh.moveTo(-0.022, -0.012); sh.lineTo(0.022, -0.012); sh.lineTo(0.022, 0.012); sh.lineTo(-0.022, 0.012);
    add(crease(new THREE.ExtrudeGeometry(sh, { steps: 40, extrudePath: c }), 40), M.ebony, Ly);
    add(tube([[s * 0.10, by + 0.04, lz - 0.05], [s * 0.11, by + 0.25, lz - 0.23], [s * 0.115, RIM_LOW + 0.03, lz - 0.42]], 0.007, 24, 8), M.ebony, Ly);
  }
  const pedalGeo = (() => { const s = new THREE.Shape(); s.moveTo(-0.010, 0.10); s.lineTo(-0.0115, -0.03); s.bezierCurveTo(-0.014, -0.07, -0.027, -0.085, -0.027, -0.120); s.bezierCurveTo(-0.027, -0.150, -0.013, -0.158, 0, -0.158); s.bezierCurveTo(0.013, -0.158, 0.027, -0.150, 0.027, -0.120); s.bezierCurveTo(0.027, -0.085, 0.014, -0.07, 0.0115, -0.03); s.lineTo(0.010, 0.10); s.closePath();
    const g = new THREE.ExtrudeGeometry(s, { depth: 0.007, bevelEnabled: true, bevelSize: 0.003, bevelThickness: 0.003, bevelSegments: 4, curveSegments: 16 }); g.rotateX(-Math.PI / 2);
    const p = g.attributes.position; for (let i = 0; i < p.count; i++) { const z = p.getZ(i); p.setY(i, p.getY(i) + 0.010 * Math.sin(clamp((z + 0.02) / 0.16) * Math.PI) - 0.10 * Math.max(0, z - 0.13) ** 1.5); } return crease(g, 40); })();
  P.userData.pedals = [-0.075, 0, 0.075].map((x, i) => { const g = new THREE.Group(); g.position.set(x, by + 0.004, lz + 0.02); Ly.add(g); const m = add(pedalGeo, M.brass, g); m.userData.pedal = i;
    const rod = add(at(cyl(0.0032, 0.0032, 0.55, 10), x * 0.42, by + 0.30, lz), M.brass, Ly); return { group: g, rod, x, y: by + 0.004, z: lz + 0.02, mesh: m }; });
  P.userData.cut = cut; P.userData.COLORS = { MAPLE };
  return P;
}

/** The wires as ribbons that face the eye: never thinner than a pixel, only fainter; a sounding one blurs out to its swing. */
function buildStrings(P, seg, cut, q) {
  const n = seg.length, S = 14, g = new THREE.InstancedBufferGeometry(), pos = [], idx = [];
  for (let i = 0; i <= S; i++) pos.push(-1, i / S, 0, 1, i / S, 0);
  for (let i = 0; i < S; i++) idx.push(2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2);
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(pos.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3)); g.setIndex(idx); g.instanceCount = n;
  const A = new Float32Array(n * 3), B = new Float32Array(n * 3), I = new Float32Array(n * 4);
  seg.forEach(([a, b, r, m, speak, wound], i) => { A.set(a, i * 3); B.set(b, i * 3); I.set([r, m - LOW, speak, wound], i * 4); });
  g.setAttribute('aA', new THREE.InstancedBufferAttribute(A, 3)); g.setAttribute('aB', new THREE.InstancedBufferAttribute(B, 3)); g.setAttribute('aI', new THREE.InstancedBufferAttribute(I, 4));
  const amp = new THREE.DataTexture(new Float32Array(KEYS * 4), KEYS, 1, THREE.RGBAFormat, THREE.FloatType); amp.needsUpdate = true;
  const u = { tAmp: { value: amp }, uPx: { value: 0.001 } };
  const m = std('#ffffff', 0.27, 1, { transparent: true, forceSinglePass: true, side: THREE.DoubleSide, envMapIntensity: 1.3 });
  m.onBeforeCompile = (s) => { Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader.replace('#include <common>', `#include <common>
      attribute vec3 aA, aB; attribute vec4 aI; uniform sampler2D tAmp; uniform float uPx; varying float vS, vAl, vLen, vWound; varying vec3 vSide, vOut;`)
      .replace('#include <begin_vertex>', `
      vec3 dirW = aB - aA; float t = position.y; vec3 cen = mix(aA, aB, t);
      vec3 camL = (inverse(modelMatrix) * vec4(cameraPosition, 1.)).xyz; vec3 toC = camL - cen; float dist = length(toC); toC /= dist;
      vec3 side = normalize(cross(dirW, toC)); vec3 outw = normalize(cross(side, dirW));
      float sw = aI.z * texelFetch(tAmp, ivec2(int(aI.y + .5), 0), 0).r * sin(3.14159 * t);
      float w = max(aI.x, dist * uPx); vAl = min(1., .30 + aI.x / w); vAl *= w / (w + sw * .75); w += sw;
      vec3 transformed = cen + side * position.x * w; vS = position.x; vLen = t * length(dirW); vWound = aI.w * smoothstep(.02, .03, t) * smoothstep(1., .985, t);
      vSide = normalize(normalMatrix * side); vOut = normalize(normalMatrix * outw);`);
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying float vS, vAl, vLen, vWound; varying vec3 vSide, vOut;')
      .replace('#include <normal_fragment_begin>', 'vec3 normal = normalize(vSide * vS * .95 + vOut * sqrt(max(0., 1. - .9 * vS * vS))); vec3 nonPerturbedNormal = normal;')
      .replace('#include <color_fragment>', `diffuseColor.rgb = mix(vec3(.62, .63, .65), vec3(.60, .27, .12), vWound); diffuseColor.a = vAl;
        { float f = fwidth(vLen) * 1400.; float c = sin((vLen * 1400. + vS * .4) * 6.283); diffuseColor.rgb *= 1. + vWound * .38 * c * clamp(1. - f * 1.6, 0., 1.); }`); };
  cut.push(m);
  const mesh = new THREE.Mesh(g, m); mesh.frustumCulled = false; mesh.receiveShadow = true; mesh.renderOrder = 2; P.add(mesh);
  // What throws the wires' shadows on the board; not seen itself.
  const ghost = new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false }); cut.push(ghost); const sp = seg.filter((s) => s[4]);
  const sh = many(cyl(1, 1, 1, 3), ghost, sp.length, (i, M) => { const [a, b, r] = sp[i], va = V(...a), vb = V(...b), d = vb.clone().sub(va), l = d.length();
    M.compose(va.add(vb).multiplyScalar(0.5), new THREE.Quaternion().setFromUnitVectors(V(0, 1, 0), d.normalize()), V(r * 1.3, l, r * 1.3)); }); sh.receiveShadow = false; P.add(sh);
  return { mesh, amp, uniforms: u };
}
