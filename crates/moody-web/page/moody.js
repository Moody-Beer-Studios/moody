// A built-in's real window and sound on a page (crates/moody-web): the panel is drawn by
// Moody's own code into meshes that this paints with WebGL, and the sound is Moody's own
// effect running in an AudioWorklet (worklet.js). Both are one module, moody.wasm, built by
// tools/web.sh.
//
//   const fx = await Moody.mount(canvas, { effect: 'plate', wasm: 'moody.wasm', worklet: 'worklet.js' });
//   await fx.play(); fx.source('drums' | 'file'); await fx.file(file or url); fx.bypass(true); fx.stop();
//   fx.set(id, value); fx.restart(); fx.time; await fx.destroy();  options.fit: an element the panel shrinks to fit.
//   options.owner: the track named in its bar; options.drawn(), .onbypass(bypassed), .onclose():
//   its first frame painted, its switch and its cross pressed.

const Moody = (() => {
  const decoder = new TextDecoder();

  const VERTEX = `#version 300 es
    in vec2 a_pos; in vec2 a_tc; in vec4 a_col;
    uniform vec2 u_screen;
    out vec2 v_tc; out vec4 v_col;
    void main() {
      gl_Position = vec4(2.0 * a_pos.x / u_screen.x - 1.0, 1.0 - 2.0 * a_pos.y / u_screen.y, 0.0, 1.0);
      v_tc = a_tc;
      v_col = a_col;
    }`;
  const FRAGMENT = `#version 300 es
    precision mediump float;
    uniform sampler2D u_tex;
    in vec2 v_tc; in vec4 v_col;
    out vec4 colour;
    void main() { colour = v_col * texture(u_tex, v_tc); }`;

  function program(gl) {
    const shader = (kind, text) => {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      return s;
    };
    const p = gl.createProgram();
    gl.attachShader(p, shader(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(p, shader(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return p;
  }

  // egui's meshes, as ui_frame leaves them: per mesh its clip (4 f32), its texture, vertex and
  // index counts (3 u32), the vertices (x, y, u, v as f32, then rgba as 4 u8) and the indices.
  function painter(gl) {
    const p = program(gl);
    const loc = { pos: gl.getAttribLocation(p, 'a_pos'), tc: gl.getAttribLocation(p, 'a_tc'), col: gl.getAttribLocation(p, 'a_col') };
    const screen = gl.getUniformLocation(p, 'u_screen');
    const vbo = gl.createBuffer(), ibo = gl.createBuffer(), vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.enableVertexAttribArray(loc.pos);
    gl.vertexAttribPointer(loc.pos, 2, gl.FLOAT, false, 20, 0);
    gl.enableVertexAttribArray(loc.tc);
    gl.vertexAttribPointer(loc.tc, 2, gl.FLOAT, false, 20, 8);
    gl.enableVertexAttribArray(loc.col);
    gl.vertexAttribPointer(loc.col, 4, gl.UNSIGNED_BYTE, true, 20, 16);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    const textures = new Map();

    function setTextures(bytes) {
      const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      let at = 0;
      while (at < bytes.byteLength) {
        const [id, x, y, w, h, whole] = [0, 1, 2, 3, 4, 5].map((k) => view.getUint32(at + 4 * k, true));
        at += 24;
        const pixels = bytes.subarray(at, at + w * h * 4);
        at += w * h * 4;
        let t = textures.get(id);
        if (!t) {
          t = gl.createTexture();
          textures.set(id, t);
        }
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
        if (whole) {
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        } else {
          gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        }
      }
    }

    function free(ids) {
      for (const id of ids) {
        gl.deleteTexture(textures.get(id));
        textures.delete(id);
      }
    }

    function draw(bytes, count, width, height, scale) {
      gl.viewport(0, 0, width * scale, height * scale);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(p);
      gl.uniform2f(screen, width, height);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.enable(gl.SCISSOR_TEST);
      gl.bindVertexArray(vao);
      const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      let at = 0;
      for (let m = 0; m < count; m++) {
        const clip = [0, 1, 2, 3].map((k) => view.getFloat32(at + 4 * k, true));
        const [tex, nv, ni] = [0, 1, 2].map((k) => view.getUint32(at + 16 + 4 * k, true));
        at += 28;
        const vertices = bytes.subarray(at, at + nv * 20);
        at += nv * 20;
        const indices = new Uint32Array(bytes.buffer, bytes.byteOffset + at, ni);
        at += ni * 4;
        const x = Math.max(0, Math.round(clip[0] * scale)), y = Math.max(0, Math.round(clip[1] * scale));
        const r = Math.min(width * scale, Math.round(clip[2] * scale)), b = Math.min(height * scale, Math.round(clip[3] * scale));
        if (r <= x || b <= y) continue;
        gl.scissor(x, height * scale - b, r - x, b - y);
        gl.bindTexture(gl.TEXTURE_2D, textures.get(tex) ?? null);
        gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
        gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STREAM_DRAW);
        gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STREAM_DRAW);
        gl.drawElements(gl.TRIANGLES, ni, gl.UNSIGNED_INT, 0);
      }
    }

    return { setTextures, free, draw };
  }

  // The module, fetched and compiled once for every window on a page.
  const compiled = new Map();
  const load = (url) =>
    compiled.get(url) ??
    compiled.set(url, (async () => {
      const bytes = await (await fetch(url)).arrayBuffer();
      return { bytes, module: await WebAssembly.compile(bytes) };
    })()).get(url);

  async function mount(canvas, options) {
    const { bytes, module } = await load(options.wasm);
    const instance = await WebAssembly.instantiate(module, unused(module));
    const w = instance.exports;
    const text = (n) => decoder.decode(new Uint8Array(w.memory.buffer, w.text_ptr(), n));
    const names = Array.from({ length: w.effect_count() }, (_, n) => text(w.effect_name(n)));
    const titles = Array.from({ length: w.effect_count() }, (_, n) => text(w.effect_title(n)));
    let n = names.indexOf(options.effect ?? 'plate');
    if (n < 0) throw new Error(`no effect called ${options.effect}`);
    const gl = canvas.getContext('webgl2', { premultipliedAlpha: true, antialias: false });
    if (!gl) throw new Error('This browser has no WebGL 2.');
    const paint = painter(gl);
    // Until the first frame says how tall the panel is; then options.height, or the panel's.
    let height = options.height ?? 520, fitted = !!options.height;
    // The panel's width in points, and how large a point is on the page: smaller than a pixel
    // where options.fit (an element) is narrower than the panel, as a picture would be.
    let width = 0, scale = 1, shrink = 1;

    function size() {
      width = w.panel_width(n);
      const room = options.fit ? options.fit.clientWidth : width;
      shrink = room > 0 ? Math.min(1, room / width) : 1;
      scale = (window.devicePixelRatio || 1) * shrink;
      canvas.style.width = width * shrink + 'px';
      canvas.style.height = height * shrink + 'px';
      canvas.width = Math.round(width * scale);
      canvas.height = Math.round(height * scale);
    }
    size();
    w.ui_init(n, width, height, scale, !!options.light);
    const owner = (name) => {
      const coded = new TextEncoder().encode(name);
      new Uint8Array(w.memory.buffer, w.ui_text_ptr(coded.length), coded.length).set(coded);
      w.ui_owner(coded.length);
    };
    if (options.owner) owner(options.owner);

    // The pointer, in the canvas's points.
    const at = (e) => {
      const r = canvas.getBoundingClientRect();
      return [(e.clientX - r.left) / shrink, (e.clientY - r.top) / shrink];
    };
    canvas.addEventListener('pointerdown', (e) => {
      canvas.setPointerCapture(e.pointerId);
      w.ui_pointer_move(...at(e));
      w.ui_pointer_button(...at(e), true, e.shiftKey);
      e.preventDefault();
    });
    canvas.addEventListener('pointermove', (e) => { w.ui_keys(e.shiftKey); w.ui_pointer_move(...at(e)); });
    canvas.addEventListener('pointerup', (e) => w.ui_pointer_button(...at(e), false, e.shiftKey));
    canvas.addEventListener('pointerleave', () => w.ui_pointer_gone());
    canvas.addEventListener('wheel', (e) => { w.ui_wheel(e.deltaY); e.preventDefault(); }, { passive: false });
    canvas.style.touchAction = 'none';

    let audio = null, node = null, source = 'drums', file = null, bypassed = false, ended = false, drawn = false;
    // When the file last began, on the audio's clock, and how long it is.
    let began = 0, length = 0;
    // The values set since the effect was made, for a worklet made again.
    const values = new Map();
    const start = performance.now();

    function frame() {
      if (ended) return;
      const count = w.ui_frame((performance.now() - start) / 1000);
      const texLen = w.ui_textures_len();
      if (texLen) paint.setTextures(new Uint8Array(w.memory.buffer, w.ui_textures_ptr(), texLen).slice());
      const freed = w.ui_freed_len();
      if (freed) paint.free(Array.from(new Uint32Array(w.memory.buffer, w.ui_freed_ptr(), freed)));
      paint.draw(new Uint8Array(w.memory.buffer, w.ui_meshes_ptr(), w.ui_meshes_len()).slice(), count, width, height, scale);
      if (!drawn) {
        drawn = true;
        options.drawn?.();
      }
      const works = w.ui_bypass_changed();
      if (works >= 0) {
        bypassed = !works;
        node?.port.postMessage({ type: 'bypass', on: bypassed });
        options.onbypass?.(bypassed);
      }
      if (w.ui_closed()) options.onclose?.();
      const moved = w.ui_changes();
      if (moved) {
        const pairs = new Float64Array(w.memory.buffer, w.ui_changes_ptr(), moved * 2);
        for (let k = 0; k < moved; k++) {
          values.set(pairs[2 * k], pairs[2 * k + 1]);
          node?.port.postMessage({ type: 'set', id: pairs[2 * k], value: pairs[2 * k + 1] });
        }
        options.onchange?.();
      }
      if (!fitted) {
        // Sized for the next frame; this one's textures are already given.
        fitted = true;
        const fit = w.ui_fit_height();
        if (fit > 0 && fit !== height) {
          height = fit;
          size();
          w.ui_resize(width, height, scale);
        }
      }
      requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);

    function heard(e) {
      const { values, ring } = e.data;
      const ptr = w.ui_readout_ptr(values.length + ring.length);
      const into = new Float32Array(w.memory.buffer, ptr, values.length + ring.length);
      into.set(values);
      into.set(ring, values.length);
      w.ui_readout_give(values.length, ring.length);
    }

    async function connect() {
      if (node) {
        // A worklet left alone goes on running and saying what it measured, in the layout of
        // the effect it had: it is told to end, and no longer heard.
        node.port.onmessage = null;
        node.port.postMessage({ type: 'end' });
        node.disconnect();
      }
      node = new AudioWorkletNode(audio, 'moody-fx', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { bytes, n } });
      node.port.onmessage = heard;
      node.connect(audio.destination);
      node.port.postMessage({ type: 'bypass', on: bypassed });
      for (const [id, value] of values) node.port.postMessage({ type: 'set', id, value });
      if (file) node.port.postMessage({ type: 'file', left: file[0], right: file[1] });
      node.port.postMessage({ type: 'source', source: source === 'file' && file ? 1 : 0 });
    }

    return {
      names, titles,
      get effect() { return names[n]; },
      async choose(name) {
        const k = names.indexOf(name);
        if (k < 0) return;
        n = k;
        values.clear();
        fitted = !!options.height;
        size();
        w.ui_init(n, width, height, scale, !!options.light);
        if (options.owner) owner(options.owner);
        w.ui_works(!bypassed);
        if (audio) await connect();
      },
      async play() {
        if (!audio) {
          audio = new AudioContext({ latencyHint: 'interactive' });
          await audio.audioWorklet.addModule(options.worklet);
          await connect();
        }
        await audio.resume();
      },
      async stop() { await audio?.suspend(); },
      // Sets value `id` as a drag on its row would.
      set(id, value) {
        w.ui_set(id, value);
        values.set(id, value);
        node?.port.postMessage({ type: 'set', id, value });
      },
      // Ends it for good: the drawing, the worklet and the browser's audio.
      async destroy() {
        ended = true;
        if (node) {
          node.port.onmessage = null;
          node.port.postMessage({ type: 'end' });
          node.disconnect();
        }
        await audio?.close();
        // The browser keeps few WebGL contexts: a page that shows many windows gives each back.
        gl.getExtension('WEBGL_lose_context')?.loseContext();
      },
      source(s) {
        source = s;
        node?.port.postMessage({ type: 'source', source: s === 'file' && file ? 1 : 0 });
      },
      bypass(on) {
        bypassed = on;
        w.ui_works(!on);
        node?.port.postMessage({ type: 'bypass', on });
      },
      // A sound of the reader's (a File) or one of the docs' clips (its address), looped.
      async file(f) {
        if (!audio) await this.play();
        const bytes = typeof f === 'string' ? await (await fetch(f)).arrayBuffer() : await f.arrayBuffer();
        const decoded = await audio.decodeAudioData(bytes);
        const l = decoded.getChannelData(0), r = decoded.numberOfChannels > 1 ? decoded.getChannelData(1) : l;
        file = [l, r];
        source = 'file';
        began = audio.currentTime;
        length = decoded.duration;
        node.port.postMessage({ type: 'file', left: l, right: r });
        node.port.postMessage({ type: 'source', source: 1 });
      },
      // The file from its beginning again, and how far into it the sound is now, in seconds.
      restart() {
        node?.port.postMessage({ type: 'start' });
        began = audio?.currentTime ?? 0;
      },
      get time() { return audio && length ? (audio.currentTime - began) % length : 0; },
      get length() { return length; },
      get bytes() { return bytes.byteLength; },
    };
  }

  // uuid (through egui and moody-model) brings wasm-bindgen's marker imports, which are only
  // read by wasm-bindgen's own tool and never called here: they get functions that say so.
  function unused(module) {
    const imports = {};
    for (const { module: from, name } of WebAssembly.Module.imports(module)) {
      (imports[from] ??= {})[name] = () => { throw new Error(`moody.wasm called ${from}.${name}`); };
    }
    return imports;
  }

  return { mount, painter, unused };
})();
