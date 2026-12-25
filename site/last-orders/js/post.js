// From light to film: smoke lit by the two lamps, contact shade, focus, glow, and the grade.
import * as THREE from 'three';
import { noise } from './mats.js';
const VS = 'varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0., 1.); }';
const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2)), cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1); quad.frustumCulled = false;
const mat = (uniforms, fragmentShader) => new THREE.ShaderMaterial({ uniforms, vertexShader: VS, fragmentShader, depthTest: false, depthWrite: false, toneMapped: false });
const rt = (w, h, o = {}) => new THREE.WebGLRenderTarget(Math.max(2, w | 0), Math.max(2, h | 0), { type: THREE.HalfFloatType, depthBuffer: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, ...o });

export class Film {
  constructor(renderer, { samples = 4, steps = 26 } = {}) {
    this.r = renderer; this.samples = samples; const u = (v) => ({ value: v });
    const G = this.G = { tDepth: u(null), uInvP: u(new THREE.Matrix4()), uInvV: u(new THREE.Matrix4()), uP: u(new THREE.Matrix4()), uCam: u(new THREE.Vector3()), uTime: u(0), uRes: u(new THREE.Vector2()), tNoise: noise };
    const VIEW = 'uniform sampler2D tDepth; uniform mat4 uInvP; vec3 view(vec2 uv) { vec4 p = uInvP * vec4(vec3(uv, texture2D(tDepth, uv).r) * 2. - 1., 1.); return p.xyz / p.w; } float ign(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))); }';
    this.air = mat({ ...G, uL0: u(new THREE.Vector3()), uD0: u(new THREE.Vector3()), uC0: u(new THREE.Color()), uK0: u(new THREE.Vector2()), uM0: u(new THREE.Matrix4()), tS0: u(null), uL1: u(new THREE.Vector3()), uD1: u(new THREE.Vector3()), uC1: u(new THREE.Color()), uK1: u(new THREE.Vector2()), uM1: u(new THREE.Matrix4()), tS1: u(null), uSmoke: u(1), uAsh: u(new THREE.Vector3()) }, `
      #include <packing>
      varying vec2 vUv; ${VIEW} uniform mat4 uInvV, uP; uniform vec3 uCam; uniform float uTime, uSmoke; uniform vec2 uRes; uniform sampler2D tNoise, tS0, tS1; uniform vec3 uL0, uD0, uC0, uL1, uD1, uC1, uAsh; uniform vec2 uK0, uK1; uniform mat4 uM0, uM1;
      float lit(sampler2D s, mat4 m, vec3 p) { vec4 q = m * vec4(p, 1.); q.xyz /= q.w; if (any(lessThan(q.xyz, vec3(0.))) || any(greaterThan(q.xyz, vec3(1.)))) return 1.; return step(q.z - .0006, unpackRGBAToDepth(texture2D(s, q.xy))); }
      float smoke(vec3 p) { float t = uTime * .012; float a = texture2D(tNoise, p.xz * .17 + vec2(t, -t * .6)).r, b = texture2D(tNoise, vec2(p.x * .31 + p.z * .22 + t * 1.3, p.y * .36 - t * 2.1)).r, c = texture2D(tNoise, vec2(p.z * .9 - t * 2., p.y * .8 - t * 4.) + a * .2).g;
        float layer = .55 + .75 * exp(-pow((p.y - 1.75) * 1.1, 2.)); vec3 d = p - uAsh; float near = exp(-dot(d.xz, d.xz) * 2.2) * smoothstep(-.1, .8, d.y); return (.10 + 1.25 * smoothstep(.30, .85, a * .5 + b * .35 + c * .22)) * layer * (1. + 1.6 * near); }
      void main() { vec3 vp = view(vUv); float dist = length(vp); vec3 wp = (uInvV * vec4(vp, 1.)).xyz, dir = (wp - uCam) / dist; float far = min(dist, 13.);
        float j = ign(gl_FragCoord.xy); vec3 sum = vec3(0.); float T = 1.;
        for (int i = 0; i < ${steps}; i++) { float f = (float(i) + j) / ${steps}.; float t = far * f * f * .55 + far * f * .45, dt = far * (1.1 * f + .45) / ${steps}.; vec3 p = uCam + dir * t; float d = smoke(p) * uSmoke * .026 * smoothstep(.02, .5, t);
          vec3 l = uL0 - p; float r2 = dot(l, l); l /= sqrt(r2); float cone = smoothstep(uK0.x, uK0.y, dot(-l, uD0)); vec3 c = vec3(0.); if (cone > 0.) c += uC0 * cone / max(r2, .06) * lit(tS0, uM0, p) * (.0085 + .034 * pow(max(dot(dir, l), 0.), 5.));
          l = uL1 - p; r2 = dot(l, l); l /= sqrt(r2); cone = smoothstep(uK1.x, uK1.y, dot(-l, uD1)); if (cone > 0.) c += uC1 * cone / max(r2, .06) * lit(tS1, uM1, p) * (.021 + .10 * pow(max(dot(dir, l), 0.), 4.));
          sum += T * d * (c + vec3(.0008, .0011, .0010)) * dt * 8.; T *= exp(-d * dt * .85); }
        // Contact shade, from the depth alone.
        vec3 n = normalize(cross(dFdx(vp), dFdy(vp))); float ao = 0., R = clamp(.016 * dist + .012, .012, .16); float a0 = j * 6.283;
        for (int i = 0; i < 9; i++) { float a = a0 + float(i) * 2.399, r = sqrt((float(i) + .5) / 9.) * R; vec3 s = vp + n * .15 * R + r * (cos(a) * normalize(cross(n, vec3(.31, .9, .2))) + sin(a) * normalize(cross(n, cross(n, vec3(.31, .9, .2))))) + n * r * .55 * fract(float(i) * .618 + j);
          vec4 q = uP * vec4(s, 1.); vec2 uv = q.xy / q.w * .5 + .5; float dz = view(uv).z - s.z; ao += step(.0012, dz) * smoothstep(R * 3., R * .4, dz); }
        ao = dist > 40. ? 1. : 1. - ao / 9. * .85; gl_FragColor = vec4(sum, ao); gl_FragColor.a *= 1.; }`);
    this.trans = null;
    this.blur = mat({ ...G, t: u(null), uD: u(new THREE.Vector2()) }, `varying vec2 vUv; ${VIEW} uniform sampler2D t; uniform vec2 uD; void main() { float z = view(vUv).z; vec4 s = vec4(0.); float w = 0., wa = 0.; for (int i = -3; i <= 3; i++) { vec2 uv = vUv + uD * float(i) * 1.6; float g = exp(-float(i * i) * .13), e = exp(-abs(view(uv).z - z) * 22. / max(.4, -z)); vec4 c = texture2D(t, uv); float k = g * mix(e, 1., .18); s.rgb += c.rgb * k; w += k; s.a += c.a * g * (e + 1e-3); wa += g * (e + 1e-3); } gl_FragColor = vec4(s.rgb / w, s.a / wa); }`);
    this.lens = mat({ ...G, t: u(null), tAir: u(null), uFocus: u(2), uAp: u(0.01), uMax: u(12) }, `varying vec2 vUv; ${VIEW} uniform sampler2D t, tAir; uniform vec2 uRes; uniform float uFocus, uAp, uMax;
      vec3 col(vec2 uv) { vec4 a = texture2D(tAir, uv); vec3 c = min(texture2D(t, uv).rgb, vec3(40.)); return max(c, vec3(0.)) * a.a + a.rgb; }
      float coc(vec2 uv) { float z = -view(uv).z; return clamp((1. / uFocus - 1. / z) * uAp * uRes.y, -uMax, uMax); }
      void main() { float c0 = coc(vUv); vec3 s = col(vUv); float w = 1.; float r0 = ign(gl_FragCoord.xy) * 6.283;
        if (uAp > 0.) for (int i = 0; i < 30; i++) { float r = sqrt((float(i) + .5) / 30.) * uMax, a = float(i) * 2.39996 + r0; vec2 uv = vUv + vec2(cos(a), sin(a)) * r / uRes; float c = coc(uv); float reach = c > c0 ? min(abs(c), abs(c0) + 1.) : abs(c); float k = smoothstep(r - 1.2, r + 1.2, reach); s += col(uv) * k; w += k; } gl_FragColor = vec4(s / w, 1.); }`);
    this.down = mat({ t: u(null), uPx: u(new THREE.Vector2()), uFirst: u(0) }, `varying vec2 vUv; uniform sampler2D t; uniform vec2 uPx; uniform float uFirst; vec3 s(float x, float y) { vec3 c = texture2D(t, vUv + vec2(x, y) * uPx).rgb; return uFirst > .5 ? c / (1. + max(c.r, max(c.g, c.b)) * .12) : c; } void main() { gl_FragColor = vec4(s(0., 0.) * .25 + (s(-1., -1.) + s(1., -1.) + s(-1., 1.) + s(1., 1.)) * .125 + (s(-2., 0.) + s(2., 0.) + s(0., -2.) + s(0., 2.)) * .0625, 1.); }`);
    this.up = mat({ t: u(null), uPx: u(new THREE.Vector2()) }, 'varying vec2 vUv; uniform sampler2D t; uniform vec2 uPx; void main() { vec3 c = vec3(0.); for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) c += texture2D(t, vUv + vec2(x, y) * uPx).rgb * float((2 - abs(x)) * (2 - abs(y))) / 16.; gl_FragColor = vec4(c, 1.); }'); this.up.blending = THREE.AdditiveBlending; this.up.transparent = true;
    this.grade = mat({ t: u(null), tBloom: u(null), uTime: G.uTime, uRes: G.uRes, uExp: u(1), uFade: u(1), uBright: u(1) }, `varying vec2 vUv; uniform sampler2D t, tBloom; uniform float uTime, uExp, uFade, uBright; uniform vec2 uRes;
      float h(vec2 p) { vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
      vec3 film(vec3 x) { x = max(x, 0.); return clamp((x * (2.35 * x + .055)) / (x * (2.25 * x + .70) + .16), 0., 1.); }
      void main() { vec2 d = vUv - .5; float r2 = dot(d, d); vec2 ca = d * r2 * .0045; vec3 c = vec3(texture2D(t, vUv + ca).r, texture2D(t, vUv).g, texture2D(t, vUv - ca).b);
        vec3 b = texture2D(tBloom, vUv).rgb; c = c * .93 + b * vec3(.085, .066, .052); c *= uExp * uBright * (1. - 1.05 * r2 * smoothstep(0., .6, r2 + .15));
        float l0 = dot(c, vec3(.3, .55, .15)); c = mix(vec3(l0), c, .88); c = film(c); float l = dot(c, vec3(.3, .55, .15));
        // Bottle glass in the shadows, lamp oil in the lights, blacks that never quite close.
        c = mix(c, c * vec3(.80, 1.03, .92), (1. - smoothstep(0., .42, l)) * .75); c = mix(c, c * vec3(1.05, .985, .88), smoothstep(.25, .9, l)); c = c * vec3(.965, .972, .955) + vec3(.0075, .0110, .0095) * (1. - l);
        float g = h(floor(vUv * uRes / max(1., uRes.y / 1100.)) + floor(uTime * 24.) * 17.) + h(floor(vUv * uRes / max(1., uRes.y / 1100.)) + floor(uTime * 24.) * 31. + 9.) - 1.; c = pow(max(c, 0.), vec3(1. / 2.2)); c += g * .026 * (1. - .55 * l); gl_FragColor = vec4(c * uFade, 1.); }`);
  }
  size(w, h) {
    for (const x of [this.main, this.a0, this.a1, this.l0, ...(this.mips ?? [])]) x?.dispose(); this.w = w; this.h = h; this.G.uRes.value.set(w, h);
    const dt = new THREE.DepthTexture(w, h, THREE.UnsignedIntType); dt.minFilter = dt.magFilter = THREE.NearestFilter; this.main = rt(w, h, { depthBuffer: true, depthTexture: dt, samples: this.samples }); this.G.tDepth.value = dt;
    this.a0 = rt(w / 2, h / 2); this.a1 = rt(w / 2, h / 2); this.l0 = rt(w, h); this.mips = Array.from({ length: 6 }, (_, i) => rt(w / 2 ** (i + 1), h / 2 ** (i + 1)));
  }
  /** Asks for every shader the film needs, the scene's too, without waiting for them. */
  compile(scene, camera) {
    const r = this.r; r.setRenderTarget(this.main); r.compile(scene, camera);
    for (const m of [this.air, this.blur, this.lens, this.down, this.up, this.grade]) { quad.material = m; r.setRenderTarget(m === this.grade ? null : this.main); r.compile(quad, cam); }
    r.setRenderTarget(null);
  }
  pass(m, to) { quad.material = m; this.r.setRenderTarget(to); this.r.render(quad, cam); }
  render(scene, camera, { lights, time, focus, aperture, smoke, exposure, fade, bright }) {
    const G = this.G, r = this.r, was = r.autoClear; r.autoClear = true; r.setRenderTarget(this.main); r.render(scene, camera);
    G.uInvP.value.copy(camera.projectionMatrixInverse); G.uP.value.copy(camera.projectionMatrix); G.uInvV.value.copy(camera.matrixWorld); G.uCam.value.setFromMatrixPosition(camera.matrixWorld); G.uTime.value = time;
    const A = this.air.uniforms; lights.forEach((l, i) => { const p = A['uL' + i].value.setFromMatrixPosition(l.matrixWorld), d = A['uD' + i].value.setFromMatrixPosition(l.target.matrixWorld).sub(p).normalize(); A['uC' + i].value.copy(l.color).multiplyScalar(l.intensity); A['uK' + i].value.set(Math.cos(l.angle), Math.cos(l.angle * (1 - l.penumbra))); A['uM' + i].value.copy(l.shadow.matrix); A['tS' + i].value = l.shadow.map?.texture ?? null; }); A.uSmoke.value = smoke;
    r.shadowMap.autoUpdate = false; this.pass(this.air, this.a0); const B = this.blur.uniforms;
    for (let i = 0; i < 2; i++) { B.t.value = this.a0.texture; B.uD.value.set((1 + i) / this.a0.width, 0); this.pass(this.blur, this.a1); B.t.value = this.a1.texture; B.uD.value.set(0, (1 + i) / this.a0.height); this.pass(this.blur, this.a0); }
    const L = this.lens.uniforms; L.t.value = this.main.texture; L.tAir.value = this.a0.texture; L.uFocus.value = focus; L.uAp.value = aperture; L.uMax.value = this.h / 85; this.pass(this.lens, this.l0);
    let src = this.l0; this.mips.forEach((m, i) => { const D = this.down.uniforms; D.t.value = src.texture; D.uPx.value.set(1 / src.width, 1 / src.height); D.uFirst.value = i ? 0 : 1; this.pass(this.down, m); src = m; });
    r.autoClear = false; for (let i = this.mips.length - 1; i > 0; i--) { const U = this.up.uniforms; U.t.value = this.mips[i].texture; U.uPx.value.set(1 / this.mips[i].width, 1 / this.mips[i].height); this.pass(this.up, this.mips[i - 1]); } r.autoClear = was;
    const F = this.grade.uniforms; F.t.value = this.l0.texture; F.tBloom.value = this.mips[0].texture; F.uExp.value = exposure; F.uFade.value = fade; F.uBright.value = bright; this.pass(this.grade, null); r.shadowMap.autoUpdate = true;
  }
}
