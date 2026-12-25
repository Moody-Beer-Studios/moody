// The page around Moody: starts its threads (worker.js), gives it the canvas, the pointer, the
// keys, dropped files and the browser's audio (sound.js). Nothing of Moody runs on this thread,
// as a page's own thread may never wait.

(async () => {
  const canvas = document.getElementById('window'), note = document.getElementById('note');
  const tell = (text) => { note.textContent = text; note.hidden = !text; };
  let hiding = 0;
  function tellBriefly(text) {
    tell(text);
    clearTimeout(hiding);
    hiding = setTimeout(tell, 10000, '');
  }

  // Threads that share memory need a page that is isolated from others, which its server says
  // with two headers. Where it cannot (GitHub Pages), a service worker adds them.
  if (!window.crossOriginIsolated) {
    if (!window.isSecureContext || !navigator.serviceWorker) return tell('Moody needs a secure page (https) in a recent browser.');
    if (sessionStorage.getItem('isolated')) return tell('This browser does not let a page share memory between threads, which Moody needs.');
    await navigator.serviceWorker.register('isolate.js');
    await navigator.serviceWorker.ready;
    sessionStorage.setItem('isolated', '1');
    return location.reload();
  }
  sessionStorage.removeItem('isolated');

  // Two pages would write over each other's disk (disk.js): the second waits for the first to
  // close.
  const waits = setTimeout(() => tell('Moody is open in another tab or window. Close it there to go on here.'), 500);
  await new Promise((mine) => navigator.locks.request('moody-disk', () => (mine(), new Promise(() => {}))));
  clearTimeout(waits);

  const fetched = async (url) => {
    const answer = await fetch(url);
    if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
    return answer;
  };

  // The song to open: a folder of files and the list of them (tools/page.sh makes it).
  const song = async () => {
    const list = await fetch('song/files.json');
    if (!list.ok) return { files: [], open: [] };
    const { open, files } = await list.json();
    const bytes = await Promise.all(files.map(async (f) =>
      (await fetched('song/' + f.split('/').map(encodeURIComponent).join('/'))).arrayBuffer()));
    return { files: files.map((f, k) => ['/home/Music/' + f, bytes[k]]), open: open.map((f) => '/home/Music/' + f) };
  };

  tell('Loading Moody…');
  let module, brought;
  try {
    [module, brought] = await Promise.all([fetched('moody-page.wasm').then((a) => WebAssembly.compileStreaming(a)), song()]);
  } catch (e) {
    return tell(`Moody could not be loaded: ${e.message}`);
  }
  // In pages of 64 KB: what tools/page.sh links the module with (64 MB, up to 2 GB).
  const memory = new WebAssembly.Memory({ initial: 1024, maximum: 32768, shared: true });

  const MOST = 64, SPARE = 6, SLOT = 3, NONE = 0, FREE = 1;
  const slots = new Int32Array(new SharedArrayBuffer(4 * (1 + SLOT * MOST)));
  let threads = 0, coming = 0;
  const state = (n) => Atomics.load(slots, 1 + SLOT * n);
  function keepSpare() {
    let spare = 0;
    for (let n = 0; n < threads; n++) if (state(n) === FREE || state(n) === NONE) spare++;
    for (; spare < SPARE && threads < MOST; spare++) {
      const worker = new Worker('worker.js', { name: `Moody thread ${threads}` });
      worker.onmessage = hear;
      worker.onerror = (e) => stopped(e.message);
      worker.postMessage({ type: 'thread', module, memory, slots, slot: threads++ });
    }
  }

  function stopped(why) {
    console.error(why);
    clearTimeout(hiding);
    tell('Moody stopped working. Reload the page to start it again.');
  }

  const CURSORS = {
    Default: 'default', None: 'none', PointingHand: 'pointer', ResizeHorizontal: 'ew-resize', ResizeVertical: 'ns-resize',
    ResizeNeSw: 'nesw-resize', ResizeNwSe: 'nwse-resize', ResizeEast: 'e-resize', ResizeWest: 'w-resize',
    ResizeNorth: 'n-resize', ResizeSouth: 's-resize', ResizeColumn: 'col-resize', ResizeRow: 'row-resize',
    ResizeNorthEast: 'ne-resize', ResizeNorthWest: 'nw-resize', ResizeSouthEast: 'se-resize', ResizeSouthWest: 'sw-resize',
  };
  const cursor = (name) => CURSORS[name] ?? name.replace(/(?<!^)([A-Z])/g, '-$1').toLowerCase();

  let ring = null, ready = null, keeps = true, unkept = false, notKept = false;
  function hear({ data }) {
    if (data.type === 'spawned') keepSpare();
    else if (data.type === 'ready') ready();
    else if (data.type === 'failed') stopped(data.why);
    else if (data.type === 'opened') ring = data;
    else if (data.type === 'drawn') {
      if (keeps) tell('');
      else tellBriefly('This browser keeps no files for this page: what you make here is gone once you close it.');
    } else if (data.type === 'keepsNothing') keeps = false;
    else if (data.type === 'unkept') {
      unkept = data.unkept;
      if (!unkept) notKept = false;
    } else if (data.type === 'notKept') {
      console.error(data.why);
      if (!notKept) tellBriefly('The browser could not keep the last changes. It may have no room left.');
      notKept = true;
    }
    else if (data.type === 'cursor') canvas.style.cursor = cursor(data.name);
    else if (data.type === 'copy') navigator.clipboard?.writeText(data.text).catch(() => {});
    else if (data.type === 'url') window.open(data.url, '_blank', 'noopener');
  }

  const size = () => ({ width: canvas.clientWidth, height: canvas.clientHeight, scale: window.devicePixelRatio || 1 });
  const moody = new Worker('worker.js', { name: 'Moody window' });
  moody.onmessage = hear;
  moody.onerror = (e) => stopped(e.message);
  const offscreen = canvas.transferControlToOffscreen();
  moody.postMessage({ type: 'window', module, memory, slots, canvas: offscreen, ...brought, ...size() }, [offscreen]);

  // The window's instance sets the memory up; then come the first threads, as Moody starts some
  // when it opens.
  await new Promise((done) => { ready = done; });
  keepSpare();
  const waiting = () => [...Array(SPARE).keys()].some((n) => state(n) !== FREE);
  while (waiting()) await new Promise((done) => setTimeout(done, 10));
  moody.postMessage({ type: 'go' });

  new ResizeObserver(() => moody.postMessage({ type: 'size', ...size() })).observe(canvas);

  // The browser holds audio back until the page is touched.
  let audio = null;
  async function sound() {
    if (!ring) return;
    if (!audio) {
      // Asked for once the page is used: without it a browser short of room may clear the disk.
      navigator.storage?.persist?.().catch(() => {});
      audio = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
      await audio.audioWorklet.addModule('sound.js');
      const node = new AudioWorkletNode(audio, 'moody-sound', {
        outputChannelCount: [2], processorOptions: { memory, ring: ring.ring, frames: ring.frames, capture: ring.capture },
      });
      node.connect(audio.destination);
      const latency = new Int32Array(memory.buffer, ring.ring + 12, 1);
      const measure = () => Atomics.store(latency, 0, Math.round(((audio.baseLatency || 0) + (audio.outputLatency || 0)) * 1e6));
      measure();
      setInterval(measure, 1000);
      microphone(node);
    }
    if (audio.state !== 'running') await audio.resume();
  }

  // Opens the microphone while Moody wants one (a track is armed), and says so in the memory the
  // engine reads (`Capture`) when it may not have it.
  function microphone(node) {
    const [WANTED, REFUSED, LATENCY] = [0, 1, 2], capture = new Int32Array(memory.buffer, ring.capture, 3);
    let source = null, asking = false;
    const close = () => {
      source?.mediaStream.getTracks().forEach((t) => t.stop());
      source?.disconnect();
      source = null;
    };
    async function open() {
      try {
        // As it is: what a browser does for calls ruins an instrument.
        const plain = { echoCancellation: false, noiseSuppression: false, autoGainControl: false };
        const stream = await navigator.mediaDevices.getUserMedia({ audio: { ...plain, channelCount: { ideal: 2 }, latency: { ideal: 0 } } });
        source = audio.createMediaStreamSource(stream);
        const [track] = stream.getAudioTracks();
        track.addEventListener('ended', close);
        Atomics.store(capture, LATENCY, Math.round((track.getSettings().latency || 0) * 1e6));
        source.connect(node);
      } catch (e) {
        console.warn('No microphone:', e);
        close();
        Atomics.store(capture, REFUSED, 1);
        tellBriefly(e.name === 'NotAllowedError' ? 'The browser does not let Moody use the microphone. Allow it for this page to record.'
          : 'The browser found no microphone to record from.');
      }
    }
    // Tried again once the browser is told otherwise or something is plugged in.
    const again = () => Atomics.store(capture, REFUSED, 0);
    navigator.mediaDevices?.addEventListener('devicechange', again);
    navigator.permissions?.query({ name: 'microphone' }).then((p) => p.addEventListener('change', again)).catch(() => {});
    setInterval(async () => {
      if (asking) return;
      const wanted = Atomics.load(capture, WANTED) && !Atomics.load(capture, REFUSED);
      if (!wanted) close();
      else if (!source) {
        asking = true;
        await open();
        asking = false;
      }
    }, 100);
  }

  // The keys and the pointer, in the canvas's points.
  let held = '';
  const send = (...events) => moody.postMessage({ type: 'events', events });
  function keys(e) {
    const now = ['keys', e.altKey, e.ctrlKey, e.shiftKey, e.metaKey];
    if (String(now) === held) return [];
    held = String(now);
    return [now];
  }
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  canvas.addEventListener('pointerdown', (e) => {
    if (!e.isPrimary) return;
    sound();
    canvas.focus();
    canvas.setPointerCapture(e.pointerId);
    send(...keys(e), ['move', ...at(e)], ['button', ...at(e), e.button, true]);
    e.preventDefault();
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!e.isPrimary) return;
    // A second button pressed or let go while the first is held comes as a move.
    const more = e.button >= 0 ? [['button', ...at(e), e.button, (e.buttons & [1, 4, 2, 8, 16][e.button]) !== 0]] : [];
    send(...keys(e), ['move', ...at(e)], ...more);
  });
  for (const type of ['pointerup', 'pointercancel']) {
    canvas.addEventListener(type, (e) => e.isPrimary && send(...keys(e), ['button', ...at(e), Math.max(0, e.button), false],
      ...(e.pointerType === 'touch' ? [['gone']] : [])));
  }
  canvas.addEventListener('pointerleave', () => send(['gone']));
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('wheel', (e) => {
    const unit = [1, 16, canvas.clientHeight][e.deltaMode];
    // A pinch on a trackpad comes as a wheel with Ctrl that nobody holds.
    const pinch = e.ctrlKey && !held.split(',').slice(2, 3).includes('true');
    if (pinch) send(['zoom', Math.exp(-e.deltaY / 100)]);
    else send(...keys(e), ['wheel', -e.deltaX * unit, -e.deltaY * unit]);
    e.preventDefault();
  }, { passive: false });

  window.addEventListener('keydown', (e) => {
    sound();
    const command = e.ctrlKey || e.metaKey, said = keys(e);
    const letter = command && !e.altKey && !e.shiftKey ? e.key.toLowerCase() : '';
    if (letter === 'v') return send(...said); // `paste` below has what is to be pasted.
    if (letter === 'c' || letter === 'x') said.push([letter === 'c' ? 'copy' : 'cut']);
    else {
      said.push(['key', e.key, e.code.replace(/^Key/, ''), true, e.repeat]);
      if (e.key.length === 1 && !command) said.push(['text', e.key]);
    }
    send(...said);
    // The browser's own keys that Moody has no use for: reload, and the developer's tools.
    if (!(command && 'rRiI'.includes(e.key)) && !/^F(5|11|12)$/.test(e.key)) e.preventDefault();
  });
  window.addEventListener('keyup', (e) => send(...keys(e), ['key', e.key, e.code.replace(/^Key/, ''), false, false]));
  window.addEventListener('paste', (e) => {
    send(['paste', e.clipboardData?.getData('text/plain') ?? '']);
    e.preventDefault();
  });
  window.addEventListener('focus', () => send(['focus', true]));
  window.addEventListener('blur', () => { held = ''; send(['keys', false, false, false, false], ['focus', false]); });

  // Files dropped on the window go to Moody's disk, then to Moody where they were dropped.
  window.addEventListener('dragover', (e) => { send(['move', ...at(e)]); e.preventDefault(); });
  window.addEventListener('drop', async (e) => {
    e.preventDefault();
    const where = at(e);
    const files = await Promise.all([...e.dataTransfer.files].map(async (f) => [`/home/Dropped/${f.name}`, await f.arrayBuffer()]));
    if (!files.length) return;
    send(['move', ...where]);
    moody.postMessage({ type: 'drop', files }, files.map(([, bytes]) => bytes));
  });
  // The browser has the disk a second or two after a change: until then the page asks before it
  // goes. A phone may end a hidden page without a word.
  window.addEventListener('beforeunload', (e) => { if (unkept || !keeps) e.preventDefault(); });
  document.addEventListener('visibilitychange', () => { if (document.hidden) moody.postMessage({ type: 'keep' }); });
  window.addEventListener('pagehide', () => moody.postMessage({ type: 'close' }));
  canvas.focus();
})();
