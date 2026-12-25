// 88 keys and what is behind them. A key turns on its balance pin; its capstan lifts the wippen; the jack on the wippen
// pushes the knuckle and throws the hammer; the let-off button trips the jack just under the string; the hammer flies the
// last 1.5 mm on its own, rebounds, and the back check on the key holds it until the key comes up. The key's far end lifts
// the damper. Everything turns about the x axis, so one key is a dozen small rotations.
import * as THREE from 'three';
import { V, box, rbox, cyl, tube, at, part, soft, join, clamp, lerp, crease, many, chance } from './geom.js';
import { grit, std } from './mats.js';
import { COURSES, KEYS, LOW, BAL, STRIKE, SY, WHITE, isBlack, keyX, hammerX } from './scale.js';

const [BZ, BY] = BAL, CAP = -0.442, WP = [-0.512, 0.036], JP = [0.096, -0.003], RP = [0.048, 0.042], SP = [-0.402, 0.107];
export const REST = -0.3699, DIP = 0.010;                                   // the hammer's angle at rest; the key's depth
const LEVER = (0.096 / 0.070) * ((BZ - CAP) / -BZ), FULL = 0.0052;             // the jack's rise for a key's dip; its rise that would put the hammer on the string
const LET = 0.00504 / LEVER;                                                    // the dip at let-off
const angleAt = (rise) => REST * (1 - rise / FULL);
/** The hammer's speed at the string for a velocity, as Moody's Piano throws it (piano/action.rs), m/s. */
export const impact = (v) => 0.07 + 5 * (v / 127) ** 2.18;
/** Seconds from the first movement of the key to the blow. */
export const travel = (v) => clamp(0.0505 / impact(v), 0.016, 0.24);

export function buildAction(P, q) {
  const G = new THREE.Group(); P.add(G); const cut = P.userData.cut, M = P.userData.mats, R = chance(9);
  const keep = (m) => { cut.push(m); return m; };
  const wood = (c, o = {}) => keep(grit(std(c, 0.62), { scale: 30, smear: 0.15, stain: 0.3, end: '#9a6b3d', local: true, ...o }));
  const m = {
    ivory: keep(grit(std('#d9cdb0', 0.20, 0, { envMapIntensity: 1.1 }), { scale: 16, smear: 0.32, stain: 0.22, scratch: 0.35, local: true, end: '#b48a58',
      extra: 'diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.46, .33, .17), .42 * smoothstep(.55, .85, gA.r) + .10 * gB.b); if (gN.y < .4) { diffuseColor.rgb *= .75; roughnessFactor = .5; }' })),
    black: keep(grit(std('#0b0a0a', 0.30), { scale: 22, smear: 0.3, scratch: 0.5, local: true, end: '#3a2415', extra: 'diffuseColor.rgb += vec3(.028, .022, .017) * smoothstep(.4, .75, gA.r) * gUp;' })),
    key: wood('#b98f5c'), maple: wood('#b17d47'), dark: wood('#6a4527'), shank: wood('#bf8d52'),
    felt: keep(grit(std('#cfc6b2', 1), { scale: 60, stain: 0.35, dust: 0.1, local: true, end: '#cfc6b2' })),
    under: keep(std('#5a1f35', 1, 0, { side: THREE.DoubleSide })), green: keep(std('#234a37', 1, 0, { side: THREE.DoubleSide })), red: keep(std('#6d1512', 1, 0, { side: THREE.DoubleSide })),
    leather: keep(grit(std('#8c6b4a', 0.95), { scale: 60, stain: 0.4, local: true, end: '#8c6b4a' })), steel: M.steel, brass: M.brass, graphite: M.graphite,
    alu: keep(grit(std('#8b8578', 0.45, 0.9), { scale: 14, smear: 0.3, stain: 0.4, end: '#777' })), wool: keep(grit(std('#d8d2c2', 1), { scale: 50, local: true, end: '#d8d2c2' })),
  };
  const parts = {}, inst = (name, geo, mat, n = KEYS) => { const x = new THREE.InstancedMesh(geo, mat, n); x.castShadow = x.receiveShadow = true; x.frustumCulled = false; x.instanceMatrix.setUsage(THREE.DynamicDrawUsage); G.add(x); return (parts[name] = x); };

  // ---- Keys. The white ones come in the shapes their neighbours leave them.
  const slotOf = new Array(KEYS), shapes = new Map(), blacks = [];
  for (let i = 0; i < KEYS; i++) { const n = LOW + i; if (isBlack(n)) { slotOf[i] = ['black', blacks.length]; blacks.push(i); continue; }
    const w = WHITE / 2 - 0.00045, L = n > LOW && isBlack(n - 1) ? keyX(n - 1) - keyX(n) + 0.0066 : -w, Rr = n < 108 && isBlack(n + 1) ? keyX(n + 1) - keyX(n) - 0.0066 : w, id = L.toFixed(4) + Rr.toFixed(4);
    if (!shapes.has(id)) shapes.set(id, { L, R: Rr, w, list: [] }); slotOf[i] = [id, shapes.get(id).list.length]; shapes.get(id).list.push(i); }
  const topShape = (s, z0, in_) => { const o = new THREE.Shape(), w = s.w - in_, a = s.L + in_, b = s.R - in_; o.moveTo(-w, z0); o.lineTo(w, z0); o.lineTo(w, -0.0515); if (b < w) o.lineTo(b, -0.0515); o.lineTo(b, -0.1515); o.lineTo(a, -0.1515); if (a > -w) o.lineTo(a, -0.0515); o.lineTo(-w, -0.0515); o.closePath(); return o; };
  const ext = (sh, h, y, b) => { const g = new THREE.ExtrudeGeometry(sh, { depth: h - 2 * b, bevelEnabled: b > 0, bevelSize: b, bevelOffset: -b, bevelThickness: b, bevelSegments: 2 }); g.rotateX(Math.PI / 2); g.translate(0, y - b, 0); g.translate(0, -BY, -BZ); return crease(g, 38); };
  for (const [id, s] of shapes) { inst(id, ext(topShape(s, 0, 0), 0.0032, 0, 0.0007), m.ivory, s.list.length); inst('b' + id, ext(topShape(s, -0.0018, 0.0003), 0.0205, -0.0033, 0), m.key, s.list.length); }
  const ebony = rbox(0.0112, 0.0150, 0.0965, 0.0020, 3); { const p = ebony.attributes.position; for (let i = 0; i < p.count; i++) { const t = (p.getY(i) + 0.0075) / 0.015; p.setX(i, p.getX(i) * lerp(1, 0.80, t)); if (p.getZ(i) > 0.03) p.setZ(i, p.getZ(i) - 0.0065 * t * t); } }
  at(ebony, 0, 0.0055 - BY, -0.0525 - 0.0482 - BZ); inst('black', crease(ebony, 40), m.black, blacks.length);
  inst('bblack', at(box(0.0108, 0.020, 0.094), 0, -0.0125 - BY, -0.1005 - BZ), m.key, blacks.length);
  // The stick behind, bent a little towards its hammer; the capstan, the back check on its wire, the lead that weighs it.
  inst('stick', part([[-0.150, -0.0238], [-0.150, -0.004], [-0.285, -0.0035], [-0.315, -0.0035], [-0.500, -0.0055], [-0.602, -0.008], [-0.602, -0.021], [-0.45, -0.0238]].map(([z, y]) => [z - BZ, y - BY]), 0.0116), m.key);
  inst('buttonk', at(rbox(0.0112, 0.006, 0.036, 0.001), 0, 0.0145 + 0.003, 0), m.maple);
  inst('capstan', at(join([at(cyl(0.0042, 0.0042, 0.0085, 14), 0, 0.0040), at(cyl(0.0016, 0.0016, 0.012, 8), 0, -0.004)]), 0, -0.0045 + 0.0085 - BY - 0.0005, CAP - BZ), m.brass);
  inst('lead', at(cyl(0.0062, 0.0062, 0.0119, 18), 0, 0.004, -0.115, 0, 0, Math.PI / 2), m.graphite);
  const chz = -0.5572 - BZ; inst('checkwire', tube([[0, 0.012, chz - 0.004], [0, 0.035, chz - 0.005], [0, 0.062, chz - 0.001], [0, 0.074, chz]], 0.0011, 12, 6), m.steel);
  inst('check', part([[-0.004, 0], [0.003, -0.001], [0.0055, 0.012], [0.0035, 0.024], [-0.003, 0.022], [-0.0055, 0.010]].map(([z, y]) => [z + chz, y + 0.070]), 0.0105), m.maple);
  inst('checkskin', part([[0.003, -0.001], [0.0048, -0.001], [0.0075, 0.012], [0.0052, 0.0255], [-0.002, 0.0245], [-0.0025, 0.0225], [0.0035, 0.024], [0.0055, 0.012]].map(([z, y]) => [z + chz, y + 0.070]), 0.0107, 0), m.leather);

  // ---- Wippen, about its own flange behind; the jack, and the lever that lets a note repeat before the key is up.
  inst('wip', part([[-0.005, -0.005], [0.030, -0.0085], [0.058, -0.0125], [0.082, -0.0125], [0.100, -0.0085], [0.1015, 0.001], [0.0955, 0.002], [0.088, -0.0015], [0.058, 0.001], [0.0535, 0.012], [0.0535, 0.045], [0.0425, 0.045], [0.0405, 0.012], [0.034, 0.0015], [0.004, 0.0045], [-0.004, 0.0045]], 0.0096), m.maple);
  inst('heel', part([[0.060, -0.0125], [0.080, -0.0125], [0.079, -0.0240], [0.061, -0.0240]], 0.0094), m.green);
  inst('spoon', join([at(cyl(0.0009, 0.0009, 0.026, 6), 0, 0.012, 0.080, 0.1), at(rbox(0.006, 0.006, 0.003, 0.001), 0, 0.026, 0.0815)]), m.brass);
  inst('spring', tube([[0.0022, 0.010, 0.040], [0.0022, 0.022, 0.028], [0.0022, 0.034, 0.024], [0.0022, 0.040, 0.030], [0.0022, 0.045, 0.045], [0.0022, 0.049, 0.075]], 0.0005, 40, 5), m.brass);
  inst('jack', part([[-0.0045, -0.004], [0.0035, -0.005], [0.024, -0.0015], [0.0265, 0.001], [0.0265, 0.0055], [0.022, 0.006], [0.0045, 0.0045], [0.0030, 0.018], [0.0024, 0.0553], [-0.0024, 0.0553], [-0.0042, 0.018]], 0.0046), m.dark);
  const lev = (x) => at(part([[-0.034, 0.000], [-0.026, -0.004], [0.004, -0.005], [0.030, 0.000], [0.058, 0.0045], [0.066, 0.0055], [0.066, 0.0095], [0.036, 0.0105], [0.012, 0.0078], [-0.010, 0.0065], [-0.033, 0.0060]], 0.0024, 0.0003), x);
  inst('lever', join([lev(-0.0040), lev(0.0040), at(part([[-0.034, 0], [-0.026, -0.004], [0.004, -0.005], [0.022, -0.001], [0.022, 0.0088], [0.010, 0.0078], [-0.033, 0.0060]], 0.0056, 0.0002), 0), at(box(0.0056, 0.004, 0.006), 0, 0.0074, 0.0625), at(cyl(0.0028, 0.0028, 0.007, 10), 0, -0.0055, -0.028)]), m.maple);

  // ---- Hammers.
  inst('shank', join([at(cyl(0.0032, 0.0029, 0.106, 8), 0, 0, -0.074, -Math.PI / 2), at(part([[0.004, -0.004], [0.004, 0.0045], [-0.024, 0.0042], [-0.030, 0.0030], [-0.030, -0.0030], [-0.024, -0.0042], [-0.004, -0.0055]], 0.0092), 0)]), m.shank);
  inst('knuckle', at(cyl(0.0050, 0.0050, 0.0092, 18), 0, -0.0085, -0.017, 0, 0, Math.PI / 2), m.leather);
  inst('mould', part([[-0.1405, -0.0135], [-0.1360, -0.0165], [-0.1250, -0.0100], [-0.1238, 0.002], [-0.1270, 0.016], [-0.1288, 0.040], [-0.1312, 0.040], [-0.1330, 0.016], [-0.1362, 0.002]].map(([z, y]) => [z + 0.130, y - 0.048]), 0.0094), m.shank);
  inst('hunder', soft([[0, -0.0035], [0.0062, -0.012], [0.0068, -0.020], [0.0040, -0.030], [0.0016, -0.0315], [-0.0016, -0.0315], [-0.0040, -0.030], [-0.0068, -0.020], [-0.0062, -0.012]], 0.0098, 0.0004, 40), m.under);
  inst('hfelt', soft([[0, 0], [0.0062, -0.0040], [0.0101, -0.0115], [0.0102, -0.019], [0.0072, -0.0275], [0.0036, -0.0300], [0.0066, -0.0200], [0.0058, -0.0125], [0, -0.0070], [-0.0058, -0.0125], [-0.0066, -0.0200], [-0.0036, -0.0300], [-0.0072, -0.0275], [-0.0102, -0.019], [-0.0101, -0.0115], [-0.0062, -0.0040]], 0.0100, 0.0008, 90), m.felt);

  // ---- Dampers, for the keys up to F6.
  const D = COURSES.filter((c) => c.damper).length;
  inst('dlever', part([[-0.004, -0.004], [0.030, -0.005], [0.098, -0.003], [0.104, 0.000], [0.104, 0.006], [0.070, 0.0065], [0.030, 0.0055], [-0.004, 0.0045]], 0.0085), m.maple, D);
  inst('dwire', at(cyl(0.0008, 0.0008, 0.168, 6), 0, 0.084, 0), m.steel, D);
  inst('dhead', at(rbox(0.0088, 0.017, 1, 0.0012), 0, 0.0145, 0), M.ebony, D); inst('dfelt', at(rbox(0.0092, 0.0065, 1, 0.001), 0, 0.003, 0), m.wool, D);

  // ---- What stands still: rails, flanges, buttons, the frame under the keys.
  const S = (g, mat) => { const x = new THREE.Mesh(g, mat); x.castShadow = x.receiveShadow = true; G.add(x); return x; };
  const W = 1.226, ofKey = (mesh, key) => mesh.geometry.setAttribute('aKey', new THREE.InstancedBufferAttribute(Float32Array.from({ length: mesh.count }, (_, j) => key(j) + 1), 1));   // for the cut (mats.js)
  const fixed = (geo, mat, x, n = KEYS) => { const x_ = many(geo, mat, n, (i, mm) => mm.makeTranslation(x(i), 0, 0)); ofKey(x_, (j) => j); G.add(x_); };
  for (const [name, mesh] of Object.entries(parts)) { const s = shapes.get(name) ?? shapes.get(name.slice(1)); ofKey(mesh, s ? (j) => s.list[j] : name === 'black' || name === 'bblack' ? (j) => blacks[j] : (j) => j); }
  const hx = (i) => hammerX(LOW + i), yaw = (i) => COURSES[i].a, px = (i) => hx(i) - 0.130 * Math.sin(yaw(i));
  S(at(rbox(W, 0.020, 0.030, 0.003), 0, 0.1085, -0.3695), m.alu); S(at(rbox(W, 0.016, 0.014, 0.002), 0, 0.0765, -0.3785), m.maple); S(at(rbox(W, 0.020, 0.018, 0.003), 0, 0.022, -0.5315), m.alu);
  fixed(part([[-0.4055, 0.103], [-0.4055, 0.1115], [-0.398, 0.1125], [-0.366, 0.1215], [-0.356, 0.1215], [-0.356, 0.1187], [-0.384, 0.1187], [-0.385, 0.100], [-0.396, 0.100]], 0.0088), m.maple, px);
  fixed(join([at(cyl(0.0011, 0.0011, 0.018, 6), 0, 0.100, -0.4005), at(cyl(0.0030, 0.0030, 0.003, 10), 0, 0.1125, -0.4005)]), m.brass, px);          // drop screws
  fixed(join([at(cyl(0.0008, 0.0008, 0.024, 6), 0, 0.060, -0.392), at(cyl(0.0035, 0.0035, 0.007, 12), 0, 0.0502, -0.392)]), m.dark, px);               // let-off buttons
  fixed(at(cyl(0.0036, 0.0036, 0.0016, 12), 0, 0.0461, -0.392), m.green, px);
  fixed(part([[-0.507, 0.0325], [-0.507, 0.0405], [-0.517, 0.0405], [-0.522, 0.032], [-0.540, 0.032], [-0.540, 0.012], [-0.5235, 0.012], [-0.522, 0.030]], 0.0088), m.maple, px);
  for (const x of [-0.613, hammerX(47) + 0.0156, hammerX(66) + 0.0156, hammerX(87) + 0.0156, 0.613]) S(at(part([[-0.352, -0.028], [-0.372, -0.028], [-0.374, 0.060], [-0.390, 0.070], [-0.396, 0.050], [-0.500, 0.012], [-0.505, -0.028], [-0.545, -0.028], [-0.545, 0.030], [-0.522, 0.040], [-0.405, 0.092], [-0.386, 0.122], [-0.352, 0.122]], 0.006, 0.0008), x), m.alu);
  for (const [z, d, h] of [[-0.018, 0.045, 0.012], [BZ, 0.05, 0.016], [-0.585, 0.045, 0.011]]) S(at(box(1.235, h, d), 0, -0.047 + h / 2, z), m.maple);
  S(at(box(1.235, 0.006, 0.030), 0, -0.033, -0.585), m.green);
  G.add(many(at(cyl(0.0021, 0.0021, 0.048, 8), 0, -0.012, BZ), m.steel, KEYS, (i, mm) => mm.makeTranslation(lerp(keyX(LOW + i), hx(i), 0.5), 0, 0)));
  G.add(many(join([at(cyl(0.007, 0.007, 0.004, 14), 0, -0.029, BZ)]), m.red, KEYS, (i, mm) => mm.makeTranslation(lerp(keyX(LOW + i), hx(i), 0.5), 0, 0)));
  G.add(many(at(cyl(0.0085, 0.0085, 0.004, 16), 0, -0.0365, -0.020), m.green, KEYS, (i, mm) => mm.makeTranslation(keyX(LOW + i), 0, isBlack(LOW + i) ? -0.045 : 0)));
  G.add(many(at(cyl(0.002, 0.002, 0.022, 8), 0, -0.027, -0.020), m.steel, KEYS, (i, mm) => mm.makeTranslation(keyX(LOW + i), 0, isBlack(LOW + i) ? -0.045 : 0)));
  // The damper tray, lifted by the right pedal, and the rail that guides the wires; these stay when the action shifts.
  const still = new THREE.Group(); P.add(still); for (const k of ['dlever', 'dwire', 'dhead', 'dfelt']) still.add(parts[k]);
  const tray = new THREE.Mesh(at(rbox(1.25, 0.010, 0.030, 0.002), 0, -0.012, -0.640), m.maple); still.add(tray);
  for (const [g, mat] of [[at(rbox(1.25, 0.014, 0.016, 0.002), 0, 0.088, -0.625), m.maple], [at(rbox(1.25, 0.022, 0.018, 0.002), 0, 0.001, -0.712), m.maple]]) { const x = new THREE.Mesh(g, mat); x.castShadow = x.receiveShadow = true; still.add(x); }

  // ---- Moving it.
  const X = (mesh, i, x, y, z, th, { shear = 0, yaw: b = 0, sx = 1, sy = 1, sz = 1 } = {}) => {
    const a = mesh.instanceMatrix.array, o = i * 16, c = Math.cos(th), s = Math.sin(th), cb = Math.cos(-b), sb = Math.sin(-b);
    a[o] = cb * sx; a[o + 1] = 0; a[o + 2] = -sb * sx; a[o + 3] = 0;
    a[o + 4] = s * sb * sy; a[o + 5] = c * sy; a[o + 6] = s * cb * sy; a[o + 7] = 0;
    a[o + 8] = (c * sb + shear) * sz; a[o + 9] = -s * sz; a[o + 10] = c * cb * sz; a[o + 11] = 0;
    a[o + 12] = x; a[o + 13] = y; a[o + 14] = z; a[o + 15] = 1; mesh.instanceMatrix.needsUpdate = true;
  };
  const keys = Array.from({ length: KEYS }, (_, i) => ({ i, d: 0, v: 0, phi: REST, fall: 0, state: 0, t0: 0, T: 0.05, V: 0, up: 0, down: false, lift: 0, held: false, amp: 0, hand: null, dirty: true,
    uneven: (R() - 0.5) * 0.0004, tilt: (R() - 0.5) * 0.004 }));
  function pose(k) {
    const { i, d } = k, x = keyX(LOW + i), h = hx(i), c = COURSES[i], th = d / -BZ + k.uneven * 1.2, shear = -(h - x) / 0.29;
    const [slot, j] = slotOf[i], y0 = BY + k.uneven;
    X(parts[slot], j, x, y0, BZ, th); X(parts['b' + slot], j, x, y0, BZ, th);
    const mid = lerp(x, h, 0.52), o = { shear }; for (const n of ['stick', 'buttonk', 'capstan', 'lead', 'checkwire', 'check', 'checkskin']) X(parts[n], i, mid, y0, BZ, th, o);
    const p = px(i), a = yaw(i), rise = d * LEVER, tw = -rise / 0.096, ct = Math.cos(tw), st = Math.sin(tw);
    for (const n of ['wip', 'heel', 'spoon', 'spring']) X(parts[n], i, p, WP[1], WP[0], tw);
    const at2 = ([z, y]) => [WP[0] + st * y + ct * z, WP[1] + ct * y - st * z], [jz, jy] = at2(JP), [rz, ry] = at2(RP);
    const over = Math.max(0, rise - 0.00504);
    X(parts.jack, i, p, jy, jz, tw + over / 0.0225);
    const phi = k.phi, u = FULL * (1 - phi / REST), gap = rise - u;
    X(parts.lever, i, p, ry, rz, tw + Math.max(0, over / 0.055, gap > 0 ? gap / 0.046 : 0));
    const f = { yaw: a }; X(parts.shank, i, p, SP[1], SP[0], phi, f); X(parts.knuckle, i, p, SP[1], SP[0], phi, f);
    // The head sits on the shank's end; bass heads stand higher, and all shrink towards the top.
    const g = c.hammer / 11.8, w = lerp(0.80, 1.04, g), sz = lerp(0.62, 1.12, g), bore = 0.048 + (c.y - SY), cp = Math.cos(phi), sp = Math.sin(phi);
    const hy = SP[1] + cp * bore + sp * 0.130, hz = sp * bore - cp * 0.130, X0 = p - Math.sin(a) * hz, Z0 = SP[0] + Math.cos(a) * hz;
    X(parts.mould, i, X0, hy, Z0, phi, { yaw: a, sx: 0.92 * w, sy: bore / 0.048 }); X(parts.hunder, i, X0, hy, Z0, phi, { yaw: a, sx: w, sz, sy: lerp(0.82, 1, g) }); X(parts.hfelt, i, X0, hy, Z0, phi, { yaw: a, sx: w, sz, sy: lerp(0.82, 1, g) });
    if (c.damper) { const l = k.lift, ln = lerp(0.045, 0.120, clamp((90 - c.m) / 60)), s = 0.030 + ln / 2, pt = c.along(s), pw = c.along(0.0935);
      X(parts.dlever, i, pw[0], 0.002, -0.700, -l / 0.078); X(parts.dwire, i, pw[0], 0.004 + l + (c.y - SY), -0.625, 0); const e = { yaw: c.a, sz: ln, sx: c.wires === 1 ? 0.8 : c.wires === 2 ? 1.05 : 1.25 };
      X(parts.dhead, i, pt[0], pt[1] + l + c.outer * 0.3, pt[2], 0, e); X(parts.dfelt, i, pt[0], pt[1] + l + c.outer * 0.3, pt[2], 0, { ...e, sz: ln * 0.97 }); }
  }
  const pedal = { sustain: 0, soft: 0, sost: 0 }; let sostHeld = new Set();
  const api = {
    group: G, parts, keys, pedal, tray, slotOf, shapes, blacks,
    /** A key goes down so that its hammer strikes `lead` seconds from now. */
    press(i, vel, lead = 0) { const k = keys[i]; if (k.hand !== null) return; const T = travel(vel); k.T = T; k.V = impact(vel); k.wait = lead > 0 ? lead - T : 0; if (lead <= 0) k.T = Math.min(T, 0.045); k.state = 1; k.p = 0; k.rise = !k.down; k.after = false; k.down = true; k.from = k.d; k.phi0 = k.phi; k.vel = vel; },
    release(i) { const k = keys[i]; if (k.state === 1) { if (k.wait > 0) k.rise = true; else k.after = true; } else { k.down = false; k.state = 0; } },
    /** The key under a finger that takes its time (metres); returns the blow's speed when the hammer gets away. */
    hold(i, d, dt) { const k = keys[i], was = k.d, V0 = Math.max(0, d - was) / Math.max(dt, 1e-3) * 5; k.hand = d; k.down = d > 0.002; if (was < LET && d >= LET && !k.escaped) { k.escaped = true; if (V0 > 0.09) { k.V = Math.min(V0, 5); k.state = 2; k.phi = 0; k.fall = k.V * 0.35; k.amp = Math.max(k.amp, k.V); return k.V; } } if (d < 0.005) k.escaped = false; return 0; },
    letGo(i) { const k = keys[i]; k.hand = null; k.down = false; k.state = 0; },
    sostenuto(on) { if (on) sostHeld = new Set(keys.filter((k) => k.lift > 0.001 && k.down).map((k) => k.i)); else sostHeld.clear(); pedal.sostOn = on; },
    onStrike: null,
    clear() { for (const k of keys) { Object.assign(k, { d: 0, phi: REST, state: 0, down: false, amp: 0, hand: null, after: false, rise: false }); k.dirty = true; } sostHeld.clear(); },
    step(dt) {
      const tl = pedal.sustain * 0.0075; tray.position.y = tl; G.position.x = pedal.soft * 0.0026;
      for (const k of keys) {
        const d0 = k.d, p0 = k.phi, l0 = k.lift;
        if (k.hand !== null) { k.d = k.hand; const sup = k.escaped ? angleAt(k.d * LEVER) - 0.03 : angleAt(k.d * LEVER); if (k.state === 2) fall(k, dt); else k.phi = Math.min(-0.012, sup); }
        else if (k.state === 1) {
          k.wait -= dt;
          // Struck again while it is still down: the key comes up first, in time for the blow.
          if (k.wait >= 0) { if (k.rise || k.wait < 0.09) k.d = Math.max(0, k.d - dt * (0.05 + 9 * k.d)); else k.d = Math.min(DIP, k.d + Math.max(0.05, k.V / 5) * dt); fall(k, dt); k.from = k.d; k.phi0 = k.phi; }
          else { k.p += Math.min(dt, -k.wait) / k.T; const go = Math.min(k.p, 1) ** 1.7;
            k.d = lerp(k.from, LET, go); k.phi = lerp(k.phi0, 0, go);
            if (k.p >= 1) { k.state = 2; k.phi = 0; k.fall = Math.max(0.12, k.V * 0.35); k.d = LET; k.amp = Math.max(k.amp * 0.5, k.V); api.onStrike?.(k.i, k.V); if (k.after) { k.after = false; k.down = false; k.state = 0; } } }
        } else {
          if (k.down) k.d = Math.min(DIP, k.d + Math.max(0.05, k.V / 5) * dt); else k.d = Math.max(0, k.d - dt * (0.05 + 9 * k.d));
          fall(k, dt);
        }
        const c = COURSES[k.i], damped = sostHeld.has(k.i) ? 0.006 : 0; k.lift = c.damper ? Math.max(0, (k.d - 0.0042) * 1.05, tl, damped) : 1;
        // How far the wires swing: long in the bass, short on top; the felt ends it.
        if (k.amp > 0) { const free = !c.damper || k.lift > 0.0008; k.amp *= Math.exp(-dt / (free ? lerp(3.4, 0.25, k.i / 87) : 0.10)); if (k.amp < 0.002) k.amp = 0; }
        if (k.d !== d0 || k.phi !== p0 || k.lift !== l0 || k.dirty) { pose(k); k.dirty = false; }
      }
    },
  };
  /** The hammer after the blow: down until the back check holds it, and with the key all the way. */
  function fall(k, dt) {
    if (k.phi <= REST && k.d === 0) return;
    const held = k.d > 0.0066 ? -0.115 : -9, floor = angleAt(Math.min(k.d * LEVER, 0.0046));
    if (k.phi > held) { k.fall += (k.d > 0.0066 ? 0 : 9.8 * 0.8) * dt; k.phi = Math.max(k.phi - k.fall / 0.130 * dt, held); }
    if (k.phi <= held + 1e-6) k.fall = 0;
    // Let go by the check, the hammer waits for the wippen to come down to it; its spring lifts it only a little.
    if (k.d <= 0.0066 && k.phi < floor) { k.phi = Math.min(floor, k.phi + 0.3 * dt); k.fall = 0; }
    if (k.phi < REST) k.phi = REST;
  }
  for (const k of keys) pose(k);
  P.userData.action = api; return api;
}
/** How wide a key's wires swing at a hammer speed of 1 m/s, metres. */
export const swing = (i) => lerp(0.0014, 0.00010, Math.min(1, i / 60));
