# Goose spike

Throwaway. Answers one question: can a Moody built-in be written in
[Goose](https://github.com/aardappel/goose) (Wouter van Oortmerssen's memory-safe systems
language, compiled to C) and run from Rust, and is it worth it? The saturator
(`crates/moody-dsp/src/fx/saturator.rs`) is ported line for line to
`goose/saturator.goose`, and `GooseSaturator` runs it behind Moody's `Fx` trait. Nothing
here is in Moody's workspace or build.

Tried on 2026-11-29 with Goose at commit `96bc6e2` (runtime `ce832afee04f`), Linux x86-64.

    # Goose has no packages for Linux yet: build the compiler (CMake ≥ 3.27, C++20, ~5 min)
    git clone https://github.com/aardappel/goose ../../../goose
    cmake -S ../../../goose -B ../../../goose/build -DCMAKE_BUILD_TYPE=Release
    cmake --build ../../../goose/build -j
    # (on macOS: brew install goose-lang, and GOOSE=goose)

    cargo test --release                    # the Goose one gives what the Rust one gives
    cargo run --release -- bench            # times Rust, the mirror and Goose
    cargo run --release -- other-thread     # Goose called from a second thread

`GOOSE` names the compiler (`.cargo/config.toml` points at the clone above), `CC` the C
compiler (`cc`, else `clang`), `GOOSE_CFLAGS` the flags (`-O2`).

## How it is joined

- `build.rs` runs `goose --standalone --header saturator.h -o saturator.c`, compiles the C
  (about 300 KB: the runtime comes with it) and links it as a static library.
- The Goose file `export`s six C functions. The state is a packed Goose struct that Rust
  owns as bytes: Goose states its size, `goose/size.c` checks it against C's `sizeof`, and
  every call gets a pointer to it. The buffers cross as Goose's `f32[:]`, a `{ data, len }`
  struct. Rust needs one `extern "C"` block and a `#[repr(C)]` slice: no bindgen, no new
  dependencies. Goose's licence is Apache 2.0.
- `goose_init` is called once per process before any export.

## What it found

**It matches exactly.** All three shapes, with tone, mix, auto gain, parameters changed
mid-run (the glides) and reset, give the same samples bit for bit, and the same readout.

**Speed is about the same.** Times ten seconds of stereo at 48 kHz, best of 15, on a shared
4-core cloud VM, so a run can swing 10–20 %. Times real time, one run (gcc -O2 for Goose):

| case            | block | Rust | mirror | Goose |
|-----------------|------:|-----:|-------:|------:|
| Tape            |   512 |  699 |    690 |   730 |
| Tube            |   512 |  446 |    593 |   607 |
| Hard            |   512 | 1986 |   2038 |  2373 |
| Tape, tone      |   512 |  425 |    456 |   411 |
| Tube, tone, mix |   512 |  342 |    422 |   369 |

The one large gap, Tube at 1.35×, is not Goose: the C compiler folds `tanh(0.35)` (Goose
tells it libm is pure) where LLVM calls `0.35f64.tanh()` again for every sample.
`src/mirror.rs`, the Goose file written back into Rust with that constant written out, is
as fast as Goose. Hard is 10–20 % faster in Goose in most runs (gcc's code for a clamp; it
moves with `CC=clang`); the rest is within the noise. A flat float kernel is where Goose's
own benchmarks expect no advantage, and there is none.

**Safety holds, in its own terms.** No `unsafe` and no bounds checks left in the loop
(`goose check --stats`: 4 of 4 elided, after one `assert` on the lengths). But a failed
check ends the whole process (`goose runtime error`, exit 1), and the FFI edge is as unsafe
as any C library's: Rust hands over a raw pointer and a size.

**Threads are the blocker.** A Goose library is one program per process with one global
runtime:

- Exports refuse to run while another export runs, from any thread, and the refusal ends
  the process. Two test threads processing at once killed the test run (hence
  `RUST_TEST_THREADS = 1`). In Moody the audio thread and an offline render would collide
  the same way, as would two tracks processed in parallel.
- The documented rule is stricter: call exports only from the thread that called
  `goose_init`. That is not checked in a program without workers (`other-thread` works),
  but it is the contract, and Moody prepares its effects off the audio thread.
- All Goose code must be one program (whole-program compilation, no separate Goose
  libraries), so every Goose plug-in would be built into one library.

Working around it means locking every call (on the audio thread), or keeping all Goose
calls on one thread of their own: neither fits a real-time engine.
