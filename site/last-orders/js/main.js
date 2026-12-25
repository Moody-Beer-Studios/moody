// After closing: the grand, its room, and whoever plays it.
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { Reflector } from 'three/addons/objects/Reflector.js';
import { V, clamp, lerp, smooth } from './geom.js';
import { makeNoise, noise, cuttable, cutX as plane, cutKey } from './mats.js';
import { buildPiano } from './piano.js';
import { buildAction, impact, travel, swing } from './action.js';
import { buildRoom } from './room.js';
import { Hands } from './hands.js';
import { HAND } from './handmesh.js';
import { Film } from './post.js';
import { Sound, load } from './sound.js';
import { COURSES, KEYS, LOW, isBlack, keyX, hammerX, noteName, WHITE } from './scale.js';

const $ = (id) => document.getElementById(id), KEY_Y = 0.735, small = matchMedia('(pointer: coarse)').matches || innerWidth < 700;
const breath = () => new Promise((r) => setTimeout(r, 0)), say = (s, k) => { $('load').textContent = s; $('bar').style.width = `${Math.round(k * 100)}%`; };

async function start() {
  say('Unlocking the door', 0.05); await breath();
  const files = { mp3: load('last-orders.mp3'), wasm: load(document.documentElement.dataset.piano ?? 'piano.wasm') }; for (const p of Object.values(files)) p.catch(() => {});
  const score = JSON.parse(new TextDecoder().decode(await load('score.json')));
  await Promise.race([Promise.all(['56px "Nothing You Could Do"', '500 100px "Playfair Display"', 'italic 40px "Playfair Display"'].map((f) => document.fonts.load(f).catch(() => {}))), new Promise((r) => setTimeout(r, 2500))]);
  const canvas = $('c'), renderer = new THREE.WebGLRenderer({ canvas, antialias: false, powerPreference: 'high-performance' });
  renderer.toneMapping = THREE.NoToneMapping; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFSoftShadowMap; renderer.info.autoReset = false; renderer.debug.checkShaderErrors = false;   // asking for them makes the page wait for each program by itself
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(35, 1, 0.02, 40); scene.background = new THREE.Color(0.0012, 0.0016, 0.0015);
  noise.value = makeNoise(small ? 256 : 512);
  say('Finding the light switch', 0.2); await breath(); const room = buildRoom(scene, {});
  say('Lifting the lid', 0.4); await breath(); const P = buildPiano({}); P.position.y = KEY_Y; scene.add(P); const U = P.userData;
  say('Setting 88 hammers', 0.55); await breath(); const action = buildAction(P, {});
  say('Waking whoever is still here', 0.7); await breath(); const hands = new Hands(P, action, score);

  // ---- Light. One lamp over the keys; the street through the tall window; a little from the meters and the ember.
  const lampL = new THREE.SpotLight('#ffab62', 30, 0, 1.0, 0.75, 2); lampL.position.copy(room.lamp).add(V(0, -0.035, 0)); lampL.target.position.set(0.20, 0, 0.0); lampL.castShadow = true; lampL.shadow.mapSize.setScalar(small ? 2048 : 4096); lampL.shadow.camera.near = 0.25; lampL.shadow.camera.far = 6; lampL.shadow.bias = -0.00035; lampL.shadow.normalBias = 0.0012; lampL.shadow.radius = 2.2;
  const street = new THREE.SpotLight('#9fd3c4', 1150, 0, 0.215, 0.35, 2); street.position.set(3.0, 7.9, -13.2); street.target.position.set(0.25, 0.75, -1.15); street.castShadow = true; street.shadow.mapSize.setScalar(2048); street.shadow.camera.near = 5; street.shadow.camera.far = 20; street.shadow.bias = -0.0006; street.shadow.normalBias = 0.004; street.shadow.radius = 2; street.shadow.autoUpdate = false; street.shadow.needsUpdate = true;
  const vu = new THREE.PointLight('#ffb25e', 1.5, 4, 2); vu.position.set(-1.78, 1.22, 0.75); const ember = new THREE.PointLight('#ff4a14', 0.006, 0.6, 2); ember.position.copy(room.from).add(V(0.01, 0.012, 0.006));
  const far = new THREE.PointLight('#8fc0b0', 14, 11, 2); far.position.set(-2.55, 3.0, -4.9); const bounce = new THREE.PointLight('#ff9d58', 0.75, 6, 2); bounce.position.set(0.3, 0.5, 0.95);
  const torch = new THREE.SpotLight('#fff0dc', 0, 0, 0.55, 0.8, 2); scene.add(lampL, lampL.target, street, street.target, vu, ember, far, bounce, torch, torch.target, new THREE.HemisphereLight('#31403c', '#1c120b', 0.16));

  // ---- The keys and hands in the fallboard's lacquer.
  const seen = [...new Set([...action.shapes.keys()].concat('black'))].map((k) => action.parts[k]); for (const m of [...seen, ...hands.h.flatMap((h) => h.meshes)]) m.layers.enable(1); scene.traverse((o) => { if (o.isLight) o.layers.enable(1); });
  const mirror = new Reflector(new THREE.PlaneGeometry(1.232, 0.124), { textureWidth: small ? 768 : 1536, textureHeight: small ? 256 : 512, clipBias: 0.001, multisample: 4, shader: { name: 'fallboard', uniforms: { color: { value: null }, tDiffuse: { value: null }, textureMatrix: { value: null }, tNoise: noise },
    vertexShader: 'uniform mat4 textureMatrix; varying vec4 vU; varying vec3 vP; varying vec2 vQ; void main() { vU = textureMatrix * vec4(position, 1.); vP = (modelMatrix * vec4(position, 1.)).xyz; vQ = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }',
    fragmentShader: `uniform sampler2D tDiffuse, tNoise; varying vec4 vU; varying vec3 vP; varying vec2 vQ; void main() { vec3 v = normalize(cameraPosition - vP); float f = .055 + .945 * pow(1. - abs(v.z), 5.); vec2 q = vU.xy / vU.w; float b = (.0009 + .0065 * vQ.y) * (.6 + texture2D(tNoise, vP.xy * 5.).r); vec3 c = vec3(0.); for (int i = 0; i < 8; i++) { float a = float(i) * 2.4 + 6.28 * fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584)))); c += texture2D(tDiffuse, q + b * sqrt((float(i) + .5) / 8.) * vec2(cos(a), 2. * sin(a))).rgb; } gl_FragColor = vec4(c / 8. * f * 3.4, 1.); }` } });
  mirror.camera.layers.set(1); mirror.material.blending = THREE.AdditiveBlending; mirror.material.transparent = true; mirror.material.depthWrite = false; mirror.position.set(0, 0.0740, -0.1610); mirror.rotation.x = -0.112; mirror.renderOrder = 4; P.add(mirror);
  const mirrored = mirror.onBeforeRender; mirror.onBeforeRender = function (r, s, c) { if (c !== camera) return; const bg = s.background; s.background = null; mirrored.call(this, r, s, c); s.background = bg; };

  // ---- What the black lacquer and the brass see: the room itself, taken from where the piano stands.
  const film = new Film(renderer, { samples: small ? 2 : 4, steps: small ? 16 : 26 }), pm = new THREE.PMREMGenerator(renderer), take = (p, hide) => { const t = new THREE.WebGLCubeRenderTarget(256, { type: THREE.HalfFloatType, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter }), c = new THREE.CubeCamera(0.03, 30, t); c.position.copy(p); if (!hide) { c.update(renderer, new THREE.Scene()); const e = pm.fromCubemap(t.texture).texture; t.dispose(); return e; } hide.forEach((o) => (o.visible = false)); mirror.visible = false; c.update(renderer, scene); mirror.visible = true; hide.forEach((o) => (o.visible = true)); const e = pm.fromCubemap(t.texture).texture; t.dispose(); return e; };
  let q = small ? 0.8 : 1;
  function size() { const w = innerWidth, h = innerHeight, pr = Math.min(devicePixelRatio, small ? 1.6 : 1.75) * q; renderer.setPixelRatio(pr); renderer.setSize(w, h, false); camera.aspect = w / h; film.size(Math.floor(w * pr), Math.floor(h * pr)); }
  // Most of the wait is the graphics driver making the shaders. Ask for all of them at once, in the form they are used in (with
  // something to reflect, into the film's buffer), so that it can make them side by side.
  for (const c of U.cut) cuttable(c); const dark = take(V(0, 1, 0)); scene.environment = U.mats.lid.envMap = dark; size();
  say('Letting the eyes adjust', 0.75); await breath(); film.compile(scene, camera);
  for (const all = renderer.info.programs, t0 = performance.now(); performance.now() - t0 < 30000;) { const n = all.filter((p) => p.isReady()).length; say('Letting the eyes adjust', 0.75 + 0.2 * n / all.length); if (n === all.length) break; await new Promise((r) => setTimeout(r, 30)); }
  scene.environment = take(V(0.25, 1.35, 0.35), []); scene.environmentIntensity = 0.75; { const e = take(V(-0.05, 1.12, -1.25), [U.lid]); U.mats.lid.envMap = e; U.mats.lid.envMapIntensity = 1.0; } scene.environment = take(V(0.25, 1.35, 0.35), []);
  dark.dispose();

  // ---- Playing.
  const sound = new Sound(files, score), held = new Map(), ped = { live: { 64: 0, 66: 0, 67: 0 }, piece: { 64: 0, 66: 0, 67: 0 } }; let sostWas = false, lastKey = 60, slow = 1, view = 'room', filmOn = true, cutAt = 60, cutX = 9, lastMove = performance.now(), lampUp = 1;
  const strike = (m, v, how = 'live') => { if (m < LOW || m >= LOW + KEYS) return; sound.midi(0x90, m, Math.max(1, Math.round(v))); action.press(m - LOW, v, 0); hands.press(m, v); held.set(m, (held.get(m) ?? 0) + 1); lastKey = m; $('note').textContent = `${noteName(m)}  ${Math.round(v)}`; };
  const letGo = (m) => { const n = (held.get(m) ?? 0) - 1; if (n > 0) return held.set(m, n); held.delete(m); sound.midi(0x80, m, 64); action.release(m - LOW); hands.release(m); };
  const pedalTo = (cc, v) => { ped.live[cc] = v; sound.midi(0xB0, cc, Math.round(v * 127)); };
  /** The piece's own state at `t`: which notes are still to come. */
  let next = 0, nextP = 0, ends = [], pieceT = 0, wasPlaying = false;
  const rewind = (t) => { action.clear(); ends = []; next = score.notes.findIndex((n) => n[0] > t); if (next < 0) next = score.notes.length; nextP = 0; ped.piece = { 64: 0, 66: 0, 67: 0 }; for (const m of held.keys()) action.press(m - LOW, 60, 0); pieceT = t; };
  const advance = (t) => { while (next < score.notes.length && score.notes[next][0] - 0.26 <= t) { const [on, d, p, v] = score.notes[next++]; action.press(p - LOW, v, Math.max(0.001, on - t)); ends.push([on + d, p, on]); if (v > 30 && score.notes[next - 1][4] === 1) lastKey = p; }
    ends = ends.filter(([e, p, on]) => { if (e > t) return true; if (!held.has(p) && !ends.some((x) => x[1] === p && x[2] > on && x[2] - 0.02 <= t)) action.release(p - LOW); return false; });
    while (nextP < score.pedals.length && score.pedals[nextP][0] <= t) { const [, cc, v] = score.pedals[nextP++]; ped.piece[cc] = v / 127; } pieceT = t; };
  const toggle = async () => { if (sound.playing || $('play').dataset.on === '1') { sound.want = false; $('play').dataset.on = '0'; sound.pause(); } else { $('play').dataset.on = '1'; sound.want = true; if (sound.at > score.secs - 1) sound.at = 0; $('hint').classList.add('gone'); rewind(sound.at); try { await sound.play(); } catch (e) { $('play').dataset.on = '0'; note('The recording did not load. The keys still play.'); } } ui(); };
  const note = (s, ms = 5200) => { $('say').textContent = s; $('say').classList.add('on'); clearTimeout(note.t); note.t = setTimeout(() => $('say').classList.remove('on'), ms); };

  // ---- Where one looks from.
  const VIEWS = {
    room: { name: 'Room', p: [3.75, 1.62, 2.05], t: [0.02, 1.02, -0.72], fov: 33, ap: 0.010, to: [3.05, 1.42, 2.25] },
    keys: { name: 'Keys', p: [0.50, 1.38, 0.78], t: [0.02, 0.76, -0.10], fov: 36, ap: 0.012, to: [-0.40, 1.30, 0.74] },
    action: { name: 'Mechanism', p: [0.46, 0.905, -0.33], t: [0, 0.802, -0.445], fov: 34, ap: 0.0016 },
    strings: { name: 'Strings', p: [0.62, 1.42, -0.42], t: [-0.10, 0.88, -1.02], fov: 38, ap: 0.011, to: [0.55, 1.26, -0.75] },
    ash: { name: 'Ash tray', p: [0.88, 1.13, 0.22], t: [0.53, 1.005, -0.31], fov: 34, ap: 0.016, to: [0.72, 1.10, 0.27] },
    pedals: { name: 'Pedals', p: [0.60, 0.40, 0.42], t: [0.01, 0.09, 0.05], fov: 36, ap: 0.009 },
    mics: { name: 'Mics', p: [1.72, 1.92, -0.42], t: [1.02, 1.58, -1.20], fov: 34, ap: 0.014, to: [1.86, 1.80, -0.62] },
    tape: { name: 'Tape', p: [-1.30, 1.30, 1.02], t: [-2.10, 0.86, 0.45], fov: 34, ap: 0.013, to: [-1.32, 1.26, 1.34] },
  };
  const SHOTS = [ // for the film: [seconds of music, from, to, looking at, to, lens, aperture]
    { p: [[4.4, 1.35, 1.6], [3.6, 1.30, 1.9]], t: [[0, 1.05, -0.8], [0, 1.0, -0.6]], fov: 34, ap: 0.010 }, { p: [[0.86, 1.12, 0.26], [0.74, 1.09, 0.24]], t: [[0.54, 1.02, -0.31], [0.52, 1.03, -0.31]], fov: 32, ap: 0.017 },
    { p: [[0.62, 1.10, 0.62], [0.30, 1.08, 0.60]], t: [[0.10, 0.77, -0.08], [-0.02, 0.77, -0.08]], fov: 34, ap: 0.014 }, { p: [[-0.72, 0.96, 0.60], [-0.62, 0.90, 0.46]], t: [[-0.05, 0.78, -0.08], [0.05, 0.78, -0.10]], fov: 30, ap: 0.016 },
    { act: true, fov: 32, ap: 0.0025 }, { p: [[0.62, 0.44, 0.42], [0.50, 0.28, 0.40]], t: [[0, 0.11, 0.03], [0.02, 0.08, 0.06]], fov: 34, ap: 0.010 },
    { p: [[0.55, 1.20, -0.52], [0.40, 1.17, -0.95]], t: [[-0.15, 0.89, -0.75], [-0.30, 0.89, -1.30]], fov: 38, ap: 0.014 }, { p: [[1.80, 1.86, -0.50], [1.62, 1.90, -0.55]], t: [[1.05, 1.60, -1.18], [1.0, 1.58, -1.18]], fov: 32, ap: 0.015 },
    { p: [[-2.9, 1.65, 2.5], [-2.3, 1.55, 2.6]], t: [[0, 0.95, -0.5], [0, 0.95, -0.5]], fov: 34, ap: 0.011 }, { p: [[0.05, 1.95, 0.85], [0.0, 1.72, 0.62]], t: [[0.0, 0.74, -0.10], [0.0, 0.74, -0.12]], fov: 36, ap: 0.012 },
    { p: [[-1.25, 1.30, 1.18], [-1.42, 1.24, 1.12]], t: [[-2.12, 0.88, 0.42], [-2.10, 0.86, 0.42]], fov: 30, ap: 0.014 }, { p: [[0.95, 1.02, 0.10], [0.70, 0.95, 0.22]], t: [[0.1, 0.80, -0.12], [0.0, 0.79, -0.10]], fov: 32, ap: 0.017 },
    { act: true, fov: 30, ap: 0.0025 }, { p: [[2.2, 1.25, -4.4], [1.7, 1.35, -4.6]], t: [[-0.1, 1.05, -0.8], [0, 1.05, -0.7]], fov: 34, ap: 0.010 },
  ];
  const ctl = new OrbitControls(camera, canvas); Object.assign(ctl, { enableDamping: true, dampingFactor: 0.06, minDistance: 0.12, maxDistance: 5.5, maxPolarAngle: 1.62, rotateSpeed: 0.55, zoomSpeed: 0.6, panSpeed: 0.6 });
  const cam = { p: V(...VIEWS.room.p), t: V(...VIEWS.room.t), fov: 33, ap: 0.010, from: null, k: 1 }; camera.position.copy(cam.p); ctl.target.copy(cam.t);
  const wide = (fov) => { const a = camera.aspect; return a >= 1.45 ? fov : 2 * Math.atan(Math.tan(fov * Math.PI / 360) * Math.min(1.75, 1.45 / a)) * 180 / Math.PI; };
  function goTo(name, quick = false) { view = name; filmOn = false; const v = VIEWS[name]; cam.from = { p: camera.position.clone(), t: ctl.target.clone(), fov: cam.fov, ap: cam.ap }; cam.k = quick ? 0.9999 : 0; cam.v = v; if (name === 'action') { cutAt = sound.playing ? busiest(pieceT, 12) : lastKey; note('Press any part of the mechanism and pull down slowly: the key follows your hand.'); } ui(); }
  let shot = 0, shotAt = 0, shotLen = 12, shotT = 0, cutFade = 1;
  const nextShot = (time) => { shot = (shot + 1) % SHOTS.length; shotAt = time; const bar = sound.playing ? score.bars : null; shotLen = bar ? clamp((bar.find((b) => b > pieceT + 9.5) ?? pieceT + 12) - pieceT, 7, 15) / slow : 14; if (SHOTS[shot].act) cutAt = bar ? busiest(pieceT, shotLen * slow) : lastKey; };

  // ---- Hands on it: a pointer on the keys or pedals plays; anywhere else it looks around.
  const ray = new THREE.Raycaster(), pt = new THREE.Vector2(), fingers = new Map(); const local = V(0, 0, 0);
  const aim = (e) => { const r = canvas.getBoundingClientRect(); pt.set((e.clientX - r.left) / r.width * 2 - 1, 1 - (e.clientY - r.top) / r.height * 2); ray.setFromCamera(pt, camera); return ray.ray; };
  const onPlane = (r, axis, at) => { const d = r.direction[axis]; if (Math.abs(d) < 1e-4) return null; const t = (at - r.origin[axis]) / d; return t > 0 ? r.at(t, local) : null; };
  const inAction = () => (filmOn ? SHOTS[shot].act : view === 'action' && cam.k >= 0.6);
  function keyUnder(r) { if (r.direction.y > -0.02) return null; const z0 = r.origin.z; if (z0 < -0.02) return null;
    let q = onPlane(r, 'y', KEY_Y + 0.0128); if (q && q.z < -0.054 && q.z > -0.150) for (let m = LOW; m < LOW + KEYS; m++) if (isBlack(m) && Math.abs(q.x - keyX(m)) < 0.0062) return { m, k: (q.z + 0.150) / 0.096 };
    q = onPlane(r, 'y', KEY_Y); if (!q || q.z > 0.004 || q.z < -0.150) return null; const n = Math.floor(q.x / WHITE + 26); if (n < 0 || n > 51) return null; for (let m = LOW; m < LOW + KEYS; m++) if (!isBlack(m) && Math.round((keyX(m) / WHITE + 25.5)) === n) return { m, k: (q.z + 0.150) / 0.154 }; return null; }
  function pedalUnder(r) { const q = ray.intersectObjects(U.pedals.map((p) => p.mesh), false)[0]; return q ? q.object.userData.pedal : null; }
  const CC = [67, 66, 64];
  canvas.addEventListener('pointerdown', (e) => { if (e.button > 0) return; const r = aim(e); let f = null;
    if (inAction()) { const q = onPlane(r, 'x', cutX - 0.004); if (q && q.z > -0.66 && q.z < 0.03 && q.y > KEY_Y - 0.06 && q.y < KEY_Y + 0.19) f = { kind: 'slow', m: cutAt, y: e.clientY, d: 0 }; }
    else { const k = keyUnder(r); if (k) { const v = lerp(28, 112, clamp(k.k) ** 0.9); strike(k.m, v); f = { kind: 'key', m: k.m }; } else { const p = pedalUnder(r); if (p !== null) { pedalTo(CC[p], 1); f = { kind: 'pedal', p }; } } }
    if (f) { fingers.set(e.pointerId, f); ctl.enabled = false; canvas.setPointerCapture?.(e.pointerId); sound.wake(); $('hint').classList.add('gone'); e.stopImmediatePropagation(); } }, true);
  canvas.addEventListener('pointermove', (e) => { lastMove = performance.now(); document.body.classList.remove('idle'); const f = fingers.get(e.pointerId);
    if (!f) { if (e.pointerType === 'mouse' && !e.buttons) { const r = aim(e); canvas.style.cursor = inAction() ? 'ns-resize' : keyUnder(r) || pedalUnder(r) !== null ? 'pointer' : 'grab'; } return; } e.stopImmediatePropagation();
    if (f.kind === 'key') { const k = keyUnder(aim(e)); if (k && k.m !== f.m) { letGo(f.m); strike(k.m, 64); f.m = k.m; } } else if (f.kind === 'slow') f.want = clamp((e.clientY - f.y) / 130) * 0.010; }, true);
  addEventListener('pointerdown', () => { lastMove = performance.now(); document.body.classList.remove('idle'); }, true);
  const lift = (e) => { const f = fingers.get(e.pointerId); if (!f) return; fingers.delete(e.pointerId); e.stopImmediatePropagation(); if (f.kind === 'key') letGo(f.m); else if (f.kind === 'pedal') pedalTo(CC[f.p], 0); else { action.letGo(f.m - LOW); if (f.on) sound.midi(0x80, f.m, 64); } if (!fingers.size) ctl.enabled = true; };
  addEventListener('pointerup', lift, true); addEventListener('pointercancel', lift, true); ctl.addEventListener('start', () => { filmOn = false; if (cam.k < 1) { cam.k = 1; } view = view === 'action' ? 'action' : 'free'; ui(); });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  // The computer's keys, as GarageBand has them; and anything that sends MIDI.
  const ROW = { KeyA: 0, KeyW: 1, KeyS: 2, KeyE: 3, KeyD: 4, KeyF: 5, KeyT: 6, KeyG: 7, KeyY: 8, KeyH: 9, KeyU: 10, KeyJ: 11, KeyK: 12, KeyO: 13, KeyL: 14, KeyP: 15, Semicolon: 16, Quote: 17 }, down = new Map(); let oct = 60, vel = 64;
  addEventListener('keydown', (e) => { if (e.metaKey || e.ctrlKey || e.altKey) return; const names = Object.keys(VIEWS); lastMove = performance.now();
    if (e.code in ROW) { if (!e.repeat && !down.has(e.code)) { const m = oct + ROW[e.code]; down.set(e.code, m); strike(m, vel); $('hint').classList.add('gone'); } e.preventDefault(); }
    else if (e.code === 'Space') { if (e.target.closest?.('button')) e.target.blur(); if (!e.repeat) toggle(); e.preventDefault(); } else if (e.key === 'Shift' && !e.repeat) pedalTo(64, 1);
    else if (e.code === 'KeyZ' || e.code === 'KeyX') { oct = clamp(oct + (e.code === 'KeyZ' ? -12 : 12), 24, 96); note(`Octave from ${noteName(oct)}`, 1400); } else if (e.code === 'KeyC' || e.code === 'KeyV') { vel = clamp(vel + (e.code === 'KeyC' ? -14 : 14), 12, 124); note(`Touch ${vel}`, 1400); }
    else if (/^Digit[1-8]$/.test(e.code)) goTo(names[e.code.slice(5) - 1]); else if (e.code === 'Digit0') { filmOn = true; shotT = 0; ui(); } });
  addEventListener('keyup', (e) => { if (down.has(e.code)) { letGo(down.get(e.code)); down.delete(e.code); } if (e.key === 'Shift') pedalTo(64, 0); });
  addEventListener('blur', () => { for (const m of down.values()) letGo(m); down.clear(); pedalTo(64, 0); });
  let midi = null; const listen = async () => { sound.wake(); if (!navigator.requestMIDIAccess) return note('This browser has no MIDI. Chrome, Edge and Firefox do; Safari does not.', 8000);
    try { midi = await navigator.requestMIDIAccess(); } catch { return note(self !== top ? 'This window may not use MIDI. Open the page on its own, in Chrome.' : 'The browser did not allow MIDI. You can allow it for this page in the browser’s site settings.', 9000); }
    const on = () => { let n = 0; for (const i of midi.inputs.values()) { n++; i.onmidimessage = ({ data: [s, a, b = 0] }) => { const k = s & 0xf0; if (k === 0x90 && b) strike(a, b); else if (k === 0x80 || k === 0x90) { if (held.has(a)) letGo(a); } else if (k === 0xB0 && [64, 66, 67].includes(a)) pedalTo(a, b / 127); }; } $('midi').setAttribute('aria-pressed', n > 0); note(n ? `Listening to ${[...midi.inputs.values()].map((i) => i.name).join(', ')}` : 'No MIDI keyboard found yet. Plug one in; it is picked up by itself.', 6000); }; on(); midi.onstatechange = on; };

  // ---- The few controls.
  $('views').append(...Object.entries(VIEWS).map(([k, v]) => Object.assign(document.createElement('button'), { textContent: v.name, id: 'v-' + k, onclick: () => goTo(k) })));
  function ui() { for (const k of Object.keys(VIEWS)) $('v-' + k).setAttribute('aria-pressed', !filmOn && view === k); $('film').setAttribute('aria-pressed', filmOn); $('ghost').setAttribute('aria-pressed', hands.on); $('slow').setAttribute('aria-pressed', slow < 1); const on = $('play').dataset.on === '1'; $('play').textContent = on ? 'Stop' : sound.at > 1 ? 'Go on' : 'Play'; $('play').setAttribute('aria-label', on ? 'Stop the piece' : 'Play Last orders'); }
  $('play').onclick = toggle; $('start').onclick = toggle; $('film').onclick = () => { filmOn = !filmOn; if (filmOn) nextShot(shotT); else view = 'free'; ui(); }; $('ghost').onclick = () => { hands.on = !hands.on; ui(); }; $('slow').onclick = () => { slow = slow < 1 ? 1 : 0.2; sound.setRate(slow); ui(); if (slow < 1) note('A fifth of the speed: the tape slows down with it.'); }; $('midi').onclick = listen;
  $('lamp').oninput = (e) => { lampUp = +e.target.value; }; const seek = $('seek'); seek.max = score.secs; seek.oninput = () => { sound.seek(+seek.value); rewind(+seek.value); };
  addEventListener('resize', size); let slowFrames = 0;
  size(); ui();

  // ---- The cut through the piano stays at one key long enough to watch it, then goes to the one with the most to do next.
  let cutFrom = 0, cutTo = 0, cutK = 1, cutLen = 1, cutStay = 0; const HOLD = 9;
  /** The key within reach that plays most in the seconds after `t`; a near one rather than a far one. */
  const busiest = (t, secs) => { const n = new Map(); for (const [on, , p, v] of score.notes) if (on > t + 0.3 && on < t + secs) n.set(p, (n.get(p) ?? 0) + 0.6 + v / 127); let best = cutAt, most = 1.2 * (n.get(cutAt) ?? 0); for (const [p, w] of n) { const s = w - 0.03 * Math.abs(p - cutAt); if (s > most) { most = s; best = p; } } return best; };
  function followCut(dt, on, t) {
    const held_ = [...fingers.values()].some((f) => f.kind === 'slow'), was = cutX;
    if (cutX > 2) { if (filmOn || cam.k > 0.45) { cutX = hammerX(cutAt) + 0.0064; cutK = 1; cutStay = time + (on ? HOLD : 1); } return; }
    if (cutK < 1) { cutK = Math.min(1, cutK + dt / cutLen); cutX = lerp(cutFrom, cutTo, cutK * cutK * cutK * (cutK * (6 * cutK - 15) + 10)); }
    else if (held_) cutStay = time + HOLD;
    else if (!filmOn && time > cutStay && action.keys[cutAt - LOW].state !== 1) { const to = on ? busiest(t, HOLD + 2) : held.size ? lastKey : cutAt; cutStay = time + (on ? HOLD : 2.4); if (to !== cutAt) { cutAt = to; cutFrom = cutX; cutTo = hammerX(to) + 0.0064; cutK = 0; cutLen = clamp(0.9 + 3 * Math.abs(cutTo - cutFrom), 1, 2.4); cutStay += cutLen; } }
    if (!filmOn && cam.k >= 1) { camera.position.x += cutX - was; ctl.target.x += cutX - was; }
  }

  // ---- One frame.
  let last = performance.now(), time = 0, fade = 0, focus = 3; const right = V(0, 0, 0);
  function frame(dt, draw = true) {
    const sdt = dt * slow; time += dt; shotT += dt; const on = sound.playing, t = sound.now();
    if (on) { if (t < pieceT - 0.05 || t > pieceT + 0.6 || !wasPlaying) { if (Math.abs(t - pieceT) > 0.05 || !wasPlaying) rewind(t); } advance(t); seek.value = t; if (t >= score.secs - 0.05) { sound.pause(); sound.at = 0; $('play').dataset.on = '0'; ui(); } }
    else if (wasPlaying) { for (const [, p] of ends) if (!held.has(p)) action.release(p - LOW); ends = []; ped.piece = { 64: 0, 66: 0, 67: 0 }; }
    if (on !== wasPlaying) wasPlaying = on;
    for (const f of fingers.values()) if (f.kind === 'slow') { const want = f.want ?? 0, d = f.d + clamp(want - f.d, -0.5 * dt, 0.5 * dt); const V0 = action.hold(f.m - LOW, d, dt); f.d = d; if (V0 > 0) { const v = 127 * (Math.max(0, V0 - 0.07) / 5) ** (1 / 2.18); if (v >= 3) { sound.midi(0x90, f.m, Math.round(v)); f.on = true; $('note').textContent = `${noteName(f.m)}  ${Math.round(v)}`; } } if (d < 0.003 && f.on) { sound.midi(0x80, f.m, 64); f.on = false; } }
    const pd = action.pedal; for (const [k, cc] of [['sustain', 64], ['soft', 67]]) { const to = Math.max(ped.live[cc], ped.piece[cc]); pd[k] += clamp(to - pd[k], -14 * sdt, 14 * sdt); } pd.sost = Math.max(ped.live[66], ped.piece[66]); if (pd.sost > 0.5 !== sostWas) { sostWas = !sostWas; action.sostenuto(sostWas); }
    const n = clamp(Math.ceil(sdt / 0.004), 1, 12); for (let i = 0; i < n; i++) action.step(sdt / n);
    [pd.soft, pd.sost, pd.sustain].forEach((v, i) => { const p = U.pedals[i]; p.v = (p.v ?? 0) + (v - (p.v ?? 0)) * (1 - Math.exp(-sdt * 40)); p.group.rotation.x = p.v * 0.115; p.rod.position.y = p.v * 0.008; });
    // The shoes rest on the outer pedals and go down with them; the left one waits on the floor until it is wanted.
    const sole = (s, p, k) => { const v = U.pedals[p].v ?? 0; s.rotation.x = 0.235 * k - 0.075 * v; }; sole(room.shoes[1], 2, 1); { const s = room.shoes[0]; s.userData.k = (s.userData.k ?? 0) + ((pd.soft > 0.02 ? 1 : 0) - (s.userData.k ?? 0)) * (1 - Math.exp(-sdt * 9)); const k = s.userData.k; sole(s, 0, k); s.position.x = lerp(-0.20, -0.088, k); s.position.z = lerp(0.262, 0.215, k); s.rotation.y = lerp(0.34, 0.06, k); }
    const A = U.strings.amp.image.data; for (let i = 0; i < KEYS; i++) A[i * 4] = Math.min(0.0045, swing(i) * action.keys[i].amp); U.strings.amp.needsUpdate = true;
    hands.update(t, on, sdt, time, right.copy(room.lamp).setY(room.lamp.y)); const lv = sound.measure(); room.step(dt, time, lv, on ? slow : 0);

    // The camera: the film's own shots, a chosen place, or the visitor's hand.
    let ap, act = false; const S = SHOTS[shot], c0 = 0.735;
    if (filmOn) { const k0 = (shotT - shotAt) / shotLen; if (k0 >= 1) nextShot(shotT); const k = clamp((shotT - shotAt) / shotLen), s = SHOTS[shot], e = k * k * (3 - 2 * k) * 0.35 + k * 0.65; act = !!s.act;
      if (act) { const x = cutX < 2 ? cutX : hammerX(cutAt); camera.position.set(x + lerp(0.44, 0.34, e), 0.915 - 0.02 * e, lerp(-0.26, -0.40, e)); ctl.target.set(x, 0.805, lerp(-0.40, -0.47, e)); } else { camera.position.set(...s.p[0]).lerp(right.set(...s.p[1]), e); ctl.target.set(...s.t[0]).lerp(right.set(...s.t[1]), e); }
      cam.fov = s.fov; ap = cam.ap = s.ap; camera.lookAt(ctl.target); cutFade = smooth(0, 0.5, shotT - shotAt) * smooth(0, 0.35, shotLen - (shotT - shotAt)); }
    else { cutFade = 1; act = view === 'action'; if (cam.k < 1 && cam.v) { cam.k = Math.min(1, cam.k + dt / 1.9); const e = smooth(0, 1, cam.k), x = act ? hammerX(cutAt) : 0; camera.position.lerpVectors(cam.from.p, right.set(...cam.v.p).add(V(x, 0, 0)), e); camera.position.y += Math.sin(e * Math.PI) * 0.12; ctl.target.lerpVectors(cam.from.t, right.set(...cam.v.t).add(V(x, 0, 0)), e); cam.fov = lerp(cam.from.fov, cam.v.fov, e); cam.ap = lerp(cam.from.ap, cam.v.ap, e); camera.lookAt(ctl.target); } else ctl.update(); ap = cam.ap; }
    if (act) followCut(dt, on, t); else cutX = 9;
    plane.value = cutX + action.group.position.x; cutKey.value = 0; for (let i = 0; i < KEYS && hammerX(LOW + i) + 0.0060 <= cutX; i++) cutKey.value = i + 1; mirror.visible = cutX > 2; const near = cutX < 2 ? 1 : 0; torch.userData.k = (torch.userData.k ?? 0) + (near - (torch.userData.k ?? 0)) * (near ? 0.2 : 1); torch.intensity = 1.5 * torch.userData.k; torch.position.set(cutX < 2 ? cutX + 0.62 : 1, 1.12, -0.30); torch.target.position.set(cutX < 2 ? cutX - 0.02 : 0, 0.80, -0.44);
    const fl = 1 - 0.035 * Math.max(0, Math.sin(time * 41) * Math.sin(time * 1.3) * Math.sin(time * 0.37)) ; lampL.intensity = 30 * lampUp * fl; bounce.intensity = 0.75 * lampUp; camera.fov = wide(cam.fov); camera.updateProjectionMatrix(); camera.updateMatrixWorld();
    const f = camera.position.distanceTo(ctl.target); focus += (f - focus) * (filmOn && shotT - shotAt < 0.1 ? 1 : 1 - Math.exp(-dt * 6)); U.strings.uniforms.uPx.value = Math.tan(camera.fov * Math.PI / 360) / film.h * 0.62; fade = Math.min(1, fade + dt * 0.55); room.shoes.forEach((s) => (s.visible = true));
    if (draw) { renderer.info.reset(); film.render(scene, camera, { lights: [lampL, street], time, focus, aperture: ap, smoke: act ? 0.25 : 1, exposure: act ? 1.35 : 1.25, fade: fade * (filmOn ? 0.08 + 0.92 * cutFade : 1), bright: 1 }); }
  }
  // A phone draws every other frame: it gets hot otherwise, and the piece is slow enough for it.
  const loop = (now) => { requestAnimationFrame(loop); if (small && now - last < 28) return; if (document.hidden && !sound.playing) { last = now; return; } const dt = Math.min(0.1, (now - last) / 1000); last = now; frame(dt);
    if (now - lastMove > 3800 && (sound.playing || filmOn) && $('hint').classList.contains('gone')) document.body.classList.add('idle');
    // Not every machine is a fast one: fewer pixels rather than fewer frames.
    if (time > 4 && dt > (small ? 0.045 : 0.030)) { if (++slowFrames > 70 && q > 0.45) { q *= 0.82; slowFrames = 0; size(); } } else slowFrames = Math.max(0, slowFrames - 1.5); };
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) { filmOn = false; ui(); }
  globalThis.jazz = { HANDREST: HAND.rest, keyX, plane, frame, film, scene, camera, ctl, renderer, action, hands, sound, room, P, VIEWS, SHOTS, score, rewind, advance, strike, letGo, goTo, cam, THREE, size, set: (o) => { if ('film' in o) filmOn = o.film; if ('shot' in o) { shot = o.shot; shotAt = shotT; shotLen = 1e9; if (SHOTS[shot].act) cutAt = o.key ?? lastKey; } if ('q' in o) { q = o.q; size(); } fade = 1; focus = camera.position.distanceTo(ctl.target); if ('time' in o) time = o.time; }, stats: () => renderer.info };
  say('', 1); $('veil').classList.add('gone'); if (!globalThis.JAZZ_STILL) requestAnimationFrame((n) => { last = n; loop(n); });
}
start().catch((e) => { console.error(e); $('load').textContent = 'This needs WebGL 2, and something went wrong: ' + e.message; });
