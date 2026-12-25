// What Moody asks of its system, for each of its threads (worker.js): files go to the disk in
// Moody's own memory (src/files.rs), the rest is answered here. Classic script, for importScripts.

// The threads' slots, shared by all workers: a counter for their numbers, then per slot what
// its worker does (FREE, TAKEN, RUNS) and the number and argument of the thread it is to run.
// A thread can so begin while the one that asked for it waits, which a new Worker cannot.
const NONE = 0, FREE = 1, TAKEN = 2, RUNS = 3;
const SLOT = 3;

class Quit extends Error {}

// WASI's error numbers used here.
const EAGAIN = 6, EINVAL = 28, ENOSYS = 52;

// The imports of `module` over `memory`; `instance()` is the instance once it is made.
function imports(module, memory, slots, instance) {
  const view = () => new DataView(memory.buffer);
  const encoder = new TextEncoder(), decoder = new TextDecoder();
  const environment = ['HOME=/home', 'RUST_BACKTRACE=0'].map((s) => encoder.encode(s + '\0'));
  const nap = new Int32Array(new SharedArrayBuffer(4));
  const partial = ['', '', ''];

  // Standard output and error go to the console, a line at a time.
  function say(fd, pieces, count, total) {
    let n = 0;
    for (let k = 0; k < count; k++) {
      const ptr = view().getUint32(pieces + 8 * k, true), len = view().getUint32(pieces + 8 * k + 4, true);
      partial[fd] += decoder.decode(new Uint8Array(memory.buffer, ptr, len).slice());
      n += len;
    }
    const lines = partial[fd].split('\n');
    partial[fd] = lines.pop();
    for (const line of lines) {
      (fd === 2 ? console.error : console.log)(line);
      if (fd === 2) self.postMessage({ type: 'said', line });
    }
    view().setUint32(total, n, true);
    return 0;
  }

  const own = {
    args_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return 0;
    },
    args_get: () => 0,
    environ_sizes_get(count, size) {
      view().setUint32(count, environment.length, true);
      view().setUint32(size, environment.reduce((n, e) => n + e.length, 0), true);
      return 0;
    },
    environ_get(list, text) {
      environment.forEach((e, k) => {
        view().setUint32(list + 4 * k, text, true);
        new Uint8Array(memory.buffer, text, e.length).set(e);
        text += e.length;
      });
      return 0;
    },
    clock_res_get(_, to) {
      view().setBigUint64(to, 5000n, true);
      return 0;
    },
    // Each worker's own clock began when it did: they agree only with that added.
    clock_time_get(_, __, to) {
      view().setBigUint64(to, BigInt(Math.round((performance.timeOrigin + performance.now()) * 1e6)), true);
      return 0;
    },
    random_get(to, len) {
      for (let at = 0; at < len; at += 65536) {
        const some = crypto.getRandomValues(new Uint8Array(Math.min(65536, len - at)));
        new Uint8Array(memory.buffer, to + at, some.length).set(some);
      }
      return 0;
    },
    sched_yield: () => 0,
    // Only ever a sleep: the first clock's time, passed or waited for.
    poll_oneoff(asked, answers, count, done) {
      for (let k = 0; k < count; k++) {
        const at = asked + 48 * k, v = view();
        if (v.getUint8(at + 8) !== 0) continue;
        let ms = Number(v.getBigUint64(at + 24, true)) / 1e6;
        if (v.getUint16(at + 40, true) & 1) ms -= performance.timeOrigin + performance.now();
        if (ms > 0) Atomics.wait(nap, 0, 0, ms);
        const answer = new Uint8Array(memory.buffer, answers, 32);
        answer.fill(0);
        view().setBigUint64(answers, view().getBigUint64(at, true), true);
        view().setUint32(done, 1, true);
        return 0;
      }
      return EINVAL;
    },
    proc_exit(code) {
      throw new Quit(`Moody ended (${code})`);
    },
  };

  function spawn(argument) {
    for (let at = 1; at + SLOT <= slots.length; at += SLOT) {
      if (Atomics.compareExchange(slots, at, FREE, TAKEN) !== FREE) continue;
      const id = Atomics.add(slots, 0, 1) + 1;
      slots[at + 1] = id;
      slots[at + 2] = argument;
      Atomics.store(slots, at, RUNS);
      Atomics.notify(slots, at);
      // The page keeps some workers free.
      self.postMessage({ type: 'spawned' });
      return id;
    }
    self.postMessage({ type: 'spawned' });
    return -EAGAIN;
  }

  const made = { wasi: { 'thread-spawn': spawn }, env: { memory } };
  for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
    const into = (made[from] ??= {});
    if (name in into || kind !== 'function') continue;
    if (from === 'wasi_snapshot_preview1') {
      const std = name === 'fd_write' ? say : null;
      into[name] = own[name] ?? ((...a) => {
        if (std && a[0] < 3) return std(...a);
        const answers = instance().exports['wasi_' + name];
        return answers ? answers(...a) : ENOSYS;
      });
    } else {
      // uuid brings wasm-bindgen's marker imports, which nothing calls.
      into[name] = () => { throw new Error(`Moody called ${from}.${name}`); };
    }
  }
  return made;
}
