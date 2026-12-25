// The materials: one noise for all, and `grit`, which puts dust, smears and wear on any of them.
import * as THREE from 'three';
import { chance, clamp, lerp } from './geom.js';

/** Four tiling noises in one texture: clouds, fine clouds, scratches, speckle. */
export function makeNoise(size = 512) {
  const R = chance(11), out = new Uint8Array(size * size * 4);
  const layer = (n) => { const g = new Float32Array(n * n); for (let i = 0; i < n * n; i++) g[i] = R(); return (x, y) => {
    const u = x * n, v = y * n, i = Math.floor(u), j = Math.floor(v), a = u - i, b = v - j, s = a * a * (3 - 2 * a), t = b * b * (3 - 2 * b);
    const at = (p, q) => g[((q % n) * n) + (p % n)]; return lerp(lerp(at(i, j), at(i + 1, j), s), lerp(at(i, j + 1), at(i + 1, j + 1), s), t); }; };
  const big = [4, 8, 16, 32, 64].map(layer), fine = [16, 32, 64, 128, 256].map(layer);
  const sum = (l, x, y) => l.reduce((a, f, i) => a + f(x, y) * 0.5 ** (i + 1), 0) / 0.97;
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) { const k = 4 * (y * size + x), u = x / size, v = y / size;
    out[k] = 255 * clamp((sum(big, u, v) - 0.5) * 1.9 + 0.5); out[k + 1] = 255 * clamp((sum(fine, u, v) - 0.5) * 1.9 + 0.5); out[k + 2] = 0; out[k + 3] = R() ** 14 * 255; }
  for (let i = 0; i < 260; i++) { let x = R() * size, y = R() * size, a = R() * 6.3, w = (R() - 0.5) * 0.03; const n = 20 + R() * 190, s = 40 + R() * 200;
    for (let j = 0; j < n; j++) { x += Math.cos(a); y += Math.sin(a); a += w; const k = 4 * (((y | 0) + size * 4) % size * size + ((x | 0) + size * 4) % size) + 2; out[k] = Math.max(out[k], s * Math.sin(Math.PI * j / n)); } }
  const t = new THREE.DataTexture(out, size, size); t.wrapS = t.wrapT = THREE.RepeatWrapping; t.generateMipmaps = true;
  t.minFilter = THREE.LinearMipmapLinearFilter; t.magFilter = THREE.LinearFilter; t.anisotropy = 4; t.needsUpdate = true; return t;
}
export const noise = { value: null };
/** World-space wear on a standard material. scale: per metre; smear: how far roughness wanders;
 *  dust: what settles on faces that look up; stain: darkening; scratch: fine lines in the gloss;
 *  end: the colour of a cut through it (the section view). */
export function grit(mat, { scale = 1, smear = 0.15, dust = 0, stain = 0, scratch = 0, bump = 0, end = null, local = false, extra = '' } = {}) {
  const before = mat.onBeforeCompile;
  // Numbers, not text, in the shader: materials that only differ in them share one program, and a program takes long to make.
  const wear = { uEnd: { value: new THREE.Color(end ?? 0) }, uWear: { value: new THREE.Vector4(scale, smear, stain, scratch) }, uDust: { value: dust }, uBump: { value: bump } };
  mat.onBeforeCompile = (s, r) => {
    before?.call(mat, s, r);
    s.uniforms.tNoise = noise; Object.assign(s.uniforms, wear);
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vW; varying vec3 vWN;')
      .replace('#include <project_vertex>', `#include <project_vertex>
      { vec4 w = vec4(transformed, 1.); vec3 n = objectNormal;
      #ifdef USE_INSTANCING
        ${local ? 'w.xyz += vec3(float(gl_InstanceID) * .37, 0., 0.);' : 'w = instanceMatrix * w;'} n = mat3(instanceMatrix) * n;
      #endif
        vW = ${local ? 'w.xyz' : '(modelMatrix * w).xyz'}; vWN = mat3(modelMatrix) * n; }`);
    s.fragmentShader = s.fragmentShader.replace('#include <common>', `#include <common>
      varying vec3 vW; varying vec3 vWN; uniform sampler2D tNoise; uniform vec3 uEnd; uniform vec4 uWear; uniform float uDust, uBump;
      vec4 tri(vec3 p, vec3 n) { vec3 b = pow(abs(n), vec3(4.)); b /= (b.x + b.y + b.z); return texture2D(tNoise, p.zy) * b.x + texture2D(tNoise, p.xz) * b.y + texture2D(tNoise, p.xy) * b.z; }`)
      .replace('#include <roughnessmap_fragment>', `#include <roughnessmap_fragment>
      vec3 gN = normalize(vWN); vec4 gA = tri(vW * uWear.x, gN), gB = tri(vW * uWear.x * 4.7 + .37, gN);
      float gUp = smoothstep(.35, .95, gN.y);
      roughnessFactor = clamp(roughnessFactor + uWear.y * ((gA.r - .45) * 1.4 + (gB.g - .5) * .8) + uWear.w * gB.b, .03, 1.);
      diffuseColor.rgb *= 1. - uWear.z * smoothstep(.45, .8, gA.r * .7 + gB.g * .3);
      { float d = uDust * gUp * (.35 + .9 * gA.g) + uDust * 1.5 * gUp * gB.a;
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.33, .30, .26), clamp(d * .55, 0., .8)); roughnessFactor = mix(roughnessFactor, .95, clamp(d, 0., 1.)); }
      ${extra}
      ${end !== null ? 'if (!gl_FrontFacing) { diffuseColor.rgb = uEnd * (.8 + .4 * gB.g); roughnessFactor = .85; }' : ''}`);
    if (bump) s.fragmentShader = s.fragmentShader.replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
      { vec3 q = -vViewPosition; float h = (gB.g * .7 + gA.g * .3) * uBump; vec3 dx = dFdx(q), dy = dFdy(q); vec3 r1 = cross(dy, normal), r2 = cross(normal, dx); float det = dot(dx, r1);
        vec3 g = sign(det) * (dFdx(h) * r1 + dFdy(h) * r2); normal = normalize(abs(det) * normal - g); }`);
    if (end !== null) s.fragmentShader = s.fragmentShader.replace('#include <opaque_fragment>', '#include <opaque_fragment>\n if (!gl_FrontFacing) { float q = vW.y * 2600. + 6. * gA.r; gl_FragColor.rgb = uEnd * (.20 + .05 * sin(q) * clamp(1.6 - .8 * fwidth(q), 0., 1.) * step(uEnd.b, uEnd.r * .7)); }').replace('#include <metalnessmap_fragment>', '#include <metalnessmap_fragment>\nif (!gl_FrontFacing) metalnessFactor = 0.;');
  };
  mat.customProgramCacheKey = () => JSON.stringify([bump > 0, end !== null, local, extra]);
  if (end !== null) mat.side = THREE.DoubleSide;
  return mat;
}
/** Where the piano is cut through for a look inside: what lies beyond this x, in metres, is left out,
 *  and of what belongs to a key (`aKey`, from 1) all of it or nothing: the mechanism is not sliced. */
export const cutX = { value: 9 }, cutKey = { value: 99 };
/** Lets a material be cut. By hand rather than with three's clipping planes, which its `compile` does not know of. */
export function cuttable(mat) {
  const before = mat.onBeforeCompile, key = mat.customProgramCacheKey();
  mat.onBeforeCompile = (s, r) => {
    before?.call(mat, s, r); s.uniforms.uCutX = cutX; s.uniforms.uCutKey = cutKey;
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute float aKey; uniform float uCutKey; varying float vCutX;').replace('#include <project_vertex>', `#include <project_vertex>
      { vec4 w = vec4(transformed, 1.);
      #ifdef USE_INSTANCING
        w = instanceMatrix * w;
      #endif
        vCutX = aKey > .5 ? (aKey > uCutKey + .5 ? 99. : -99.) : (modelMatrix * w).x; }`);
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying float vCutX; uniform float uCutX;').replace('#include <clipping_planes_fragment>', 'if (vCutX > uCutX) discard;');
  };
  mat.customProgramCacheKey = () => 'cut ' + key; return mat;
}
export const std = (color, roughness, metalness = 0, more = {}) => new THREE.MeshStandardMaterial({ color, roughness, metalness, ...more });

export function canvas(w, h, draw, { srgb = true, repeat = null } = {}) {
  const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(c); if (srgb) t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8;
  if (repeat) { t.wrapS = t.wrapT = THREE.RepeatWrapping; t.repeat.set(...repeat); } return t;
}
/** Wood seen along the grain: lines that wander, pores, a few darker years. */
export function woodTex(base, dark, { w = 1024, h = 512, lines = 170, seed = 3, pores = 2500, wander = 14 } = {}) {
  return canvas(w, h, (g) => { const R = chance(seed); g.fillStyle = base; g.fillRect(0, 0, w, h);
    for (let i = 0; i < lines; i++) { const y = R() * h, a = R() * 6.3, b = R() * 6.3, s = wander * (0.4 + R()); g.strokeStyle = dark; g.globalAlpha = 0.04 + R() * 0.16; g.lineWidth = 0.5 + R() * 3.5; g.beginPath();
      for (let x = 0; x <= w; x += 16) g.lineTo(x, y + s * Math.sin(2 * Math.PI * x / w + a) + s * 0.4 * Math.sin(6 * Math.PI * x / w + b)); g.stroke(); }
    g.fillStyle = dark; for (let i = 0; i < pores; i++) { g.globalAlpha = 0.1 + R() * 0.3; g.fillRect(R() * w, R() * h, 4 + R() * 18, 1); } g.globalAlpha = 1; }, { repeat: [1, 1] });
}
/** Spruce: straight, close grain. */
export const spruceTex = () => canvas(1024, 1024, (g, w, h) => { const R = chance(8); g.fillStyle = '#b98544'; g.fillRect(0, 0, w, h); let y = 0;
  while (y < h) { const s = 5 + R() * 7; g.globalAlpha = 0.25 + R() * 0.3; g.fillStyle = R() < 0.06 ? '#5f3511' : '#8b5722'; g.fillRect(0, y, w, 1 + R() * 1.6); y += s; }
  for (let i = 0; i < 9; i++) { g.globalAlpha = 0.12 + R() * 0.1; g.fillStyle = R() < 0.5 ? '#6d3f17' : '#d9a35e'; g.fillRect(0, R() * h, w, 40 + R() * 90); } g.globalAlpha = 1; }, { repeat: [1, 1] });
