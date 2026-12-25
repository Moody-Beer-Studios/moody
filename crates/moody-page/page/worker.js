// Moody's threads: one worker runs the window (`window` below), the others wait to run a
// thread when Moody starts one (`thread`). All have the one memory.

importScripts('wasi.js', 'disk.js', 'moody.js');
Error.stackTraceLimit = 40;

const failed = (e) => {
  if (!(e instanceof Quit)) self.postMessage({ type: 'failed', why: String(e?.stack ?? e) });
};

onmessage = (e) => {
  onmessage = null;
  (e.data.type === 'thread' ? thread : window_)(e.data).catch(failed);
};

async function instantiate({ module, memory, slots }) {
  let instance;
  instance = await WebAssembly.instantiate(module, imports(module, memory, slots, () => instance));
  return instance.exports;
}

async function thread(given) {
  const { slots, slot } = given;
  const w = await instantiate(given);
  const at = 1 + SLOT * slot;
  for (;;) {
    Atomics.store(slots, at, FREE);
    for (let now; (now = Atomics.load(slots, at)) !== RUNS; ) Atomics.wait(slots, at, now);
    w.wasi_thread_start(slots[at + 1], slots[at + 2]);
  }
}

async function window_(given) {
  const w = await instantiate(given);
  const { memory, canvas, files } = given;
  const encoder = new TextEncoder(), decoder = new TextDecoder();
  let { width, height, scale } = given;

  const give = (...parts) => {
    const at = w.page_give(parts.reduce((n, p) => n + p.length, 0));
    let to = at >>> 0;
    for (const p of parts) {
      new Uint8Array(memory.buffer, to, p.length).set(p);
      to += p.length;
    }
  };
  const store = (path, bytes) => {
    const name = encoder.encode(path);
    give(name, bytes);
    if (!w.page_file(name.length)) throw new Error(`no room for ${path}`);
  };

  w._initialize();
  // The first instance over the memory sets it up, and the main thread's part of it is its own:
  // only now may the threads' workers make theirs.
  self.postMessage({ type: 'ready' });
  await new Promise((go) => { self.onmessage = go; });

  const read = (length) => JSON.parse(decoder.decode(new Uint8Array(memory.buffer, w.page_told() >>> 0, length).slice()));

  // The disk as the last visit left it.
  let disk = await openDisk();
  try {
    await disk?.read((id, { changed, names, bytes }) => {
      const head = encoder.encode(JSON.stringify({ id, changed, names }));
      give(head, bytes ?? new Uint8Array());
      w.page_restore(head.length);
    });
    w.page_restored();
  } catch (e) {
    // Half a disk is not to be written over the whole one.
    disk = null;
    console.error(e);
  }
  if (!disk) self.postMessage({ type: 'keepsNothing' });

  // The page's song goes on the disk once; from then on Moody opens what was open last.
  const there = (path) => {
    give(encoder.encode(path));
    return w.page_there();
  };
  const open = given.open.filter((path) => !there(path));
  if (open.length) for (const [path, bytes] of files) store(path, new Uint8Array(bytes));

  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const gl = canvas.getContext('webgl2', { premultipliedAlpha: true, antialias: false, alpha: false });
  if (!gl) throw new Error('This browser has no WebGL 2.');
  const paint = Moody.painter(gl);

  give(encoder.encode(JSON.stringify(open)));
  w.page_open(width, height, scale);
  self.postMessage({ type: 'opened', ring: w.page_ring(), frames: w.page_ring_frames(), capture: w.page_capture() });

  // Has the browser keep what changed, a second after it last did or `now`.
  let keeping = false, again = false, keepAt = 0, unkept = false;
  async function keep(now) {
    if (!disk || (!now && performance.now() < keepAt)) return;
    if (keeping) return void (again ||= now);
    keeping = true;
    let wait = 1000;
    try {
      for (let more = true; more; ) {
        const told = read(w.page_changes());
        let at = w.page_changed() >>> 0;
        const nodes = told.nodes.map(({ size, ...node }) => {
          if (size === undefined) return node;
          at += size;
          return { ...node, bytes: new Uint8Array(memory.buffer, at - size, size).slice() };
        });
        let why = null;
        if (nodes.length || told.gone.length) await disk.write(nodes, told.gone).catch((e) => { why = e; });
        w.page_handed(!why);
        if (why) {
          self.postMessage({ type: 'notKept', why: String(why) });
          wait = 10000;
          break;
        }
        more = told.more || again;
        again = false;
      }
    } catch (e) {
      over = true;
      failed(e);
    }
    keeping = false;
    keepAt = performance.now() + wait;
  }

  const start = performance.now();
  let asked = 0, timer = 0, drawn = false, over = false, cursor = '';

  // The next frame: with the screen's next, or after a while; a hidden page has no screen, so
  // never later than a quarter of a second for it.
  function next(ms) {
    clearTimeout(timer);
    if (ms <= 4 && !asked) asked = requestAnimationFrame(() => { asked = 0; frame(); });
    timer = setTimeout(frame, ms <= 4 ? 250 : Math.min(ms, 250));
  }

  function frame() {
    if (over) return;
    try {
      const said = w.page_frame((performance.now() - start) / 1000);
      const told = read(said);
      if (told.textures) paint.setTextures(new Uint8Array(memory.buffer, w.page_textures() >>> 0, told.textures).slice());
      paint.draw(new Uint8Array(memory.buffer, w.page_meshes() >>> 0, told.meshes).slice(), told.count, width, height, scale);
      if (told.freed.length) paint.free(told.freed);
      if (told.cursor !== cursor) self.postMessage({ type: 'cursor', name: (cursor = told.cursor) });
      if (told.copy !== undefined) self.postMessage({ type: 'copy', text: told.copy });
      if (told.url) self.postMessage({ type: 'url', url: told.url });
      if (!drawn) {
        drawn = true;
        self.postMessage({ type: 'drawn' });
      }
      keep(false);
      if (unkept !== !!w.page_unkept()) self.postMessage({ type: 'unkept', unkept: (unkept = !unkept) });
      next(told.wait ?? 250);
    } catch (e) {
      over = true;
      failed(e);
    }
  }

  const hear = (event) => {
    give(encoder.encode(JSON.stringify(event)));
    w.page_event();
  };
  // Whatever fails here has stopped the window as a frame that fails does.
  self.onmessage = ({ data }) => {
    if (over) return;
    try {
      if (data.type === 'events') data.events.forEach(hear);
      else if (data.type === 'drop') {
        for (const [path, bytes] of data.files) store(path, new Uint8Array(bytes));
        hear(['drop', data.files.map(([path]) => path)]);
      } else if (data.type === 'size') {
        ({ width, height, scale } = data);
        canvas.width = Math.round(width * scale);
        canvas.height = Math.round(height * scale);
        w.page_resize(width, height, scale);
        // At once: a canvas is empty once its size is set.
        return frame();
      } else if (data.type === 'keep') keep(true);
      else if (data.type === 'close') {
        w.page_close();
        return keep(true);
      }
      next(0);
    } catch (e) {
      over = true;
      failed(e);
    }
  };
  frame();
}
