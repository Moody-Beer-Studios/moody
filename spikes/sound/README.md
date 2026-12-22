# M0 sound spike

Throwaway. Answers one question: can a Rust engine built on `cpal` and CLAP play sources of
mixed sample rates at the right pitch, keep its place when the device changes rate, host a
plugin from the real-time thread without allocating, and place a recording where it was
played? (E-1, E-2, B-5 and B-7 in `docs/SPEC.md`.)

    cargo test                                # headless checks, no audio device
    cargo run --release -- play               # the demo loop, interactive
    cargo run --release -- latency            # loopback measurement (--input-channel N)
    cargo run --release -- render out.wav     # offline render (--rate HZ, --tracks N)
    cargo run --release -- info PATH.clap     # describe a CLAP plugin

The demo is a 4-bar loop made of three generated files: drums at 44.1 kHz, bass at 48 kHz
and a stereo pad at 96 kHz (written to `media/` on first run). If any of them played at the
wrong rate the pad would be out of tune with the bass and the loop points would not meet.
It runs through "Moody Test Gain", a CLAP plugin built from this same crate, so nothing has
to be installed. `--plugin PATH.clap` loads another one, `--plugin none` bypasses hosting.

## Try this

Start with `cargo run --release -- play`. Commands are typed and ended with Enter.

| Try | How | What to listen / look for |
|---|---|---|
| Mixed rates | just listen | In tune, in time, loop repeats every 8 s with no click |
| Status | Enter | Position, device rate, engine load, worst callback time, stream errors |
| Rate change from the app | `rate 44100`, `rate 96000`, `rate 48000` | A short gap, then the music continues from the same place at the same pitch. **This changes the hardware rate of your output device**, as any DAW does |
| Rate change from outside | change the rate in Audio MIDI Setup, or plug in headphones / switch output device | "device changed … rebuilding", then it carries on |
| Plugin parameter | `param 0 0.3`, `param 0 1` | Level changes; `fx off` / `fx on` bypasses the plugin |
| Transport | `p`, `seek 30` | |
| Record | `rec`, play or clap along, `rec` again | Needs microphone permission. The take is saved to `media/`, placed on the timeline from driver timestamps and added to the running project without stopping playback |
| A real plugin | `play --plugin "/Library/Audio/Plug-Ins/CLAP/Surge XT Effects.clap"` | Use `--release`: the debug build aborts if a plugin allocates on the audio thread |
| Load | `play --tracks 99` | Engine load in the status line |
| Latency | `cargo run --release -- latency` | Plays noise bursts for 4 s at moderate level and records them. Best with a cable from an output to an input; speaker to microphone also works and adds about 3 ms per metre |

Output goes to the default output device's channels 1 and 2; recording takes channel 1 of
the default input unless `--input-channel N` says otherwise (for `play` too). Pick the
devices in System Settings → Sound.

`latency` prints the measured round trip (from the output callback's timestamp to the
input callback's timestamp), the latency the device reports, and the residual between the
two. `--buffer N` asks for a different device buffer size; the measured round trip should
not move with it.

## How it works

- **Nothing is in samples.** Items sit at positions in seconds. For every output frame the
  engine computes the exact fractional position in each source and reads it through a
  windowed-sinc kernel (`resample.rs`). There is no resampler state, so seeking, looping
  and a device rate change cannot drift or glitch. Sources already at the engine rate skip
  the kernel.
- **Plan.** The project is compiled into an immutable plan for one engine rate, off the
  audio thread, and swapped in whole between blocks. The old plan travels back through a
  ring buffer to be freed on the main thread.
- **Rate change.** The stream is dropped, which returns the processor to the main thread;
  the transport re-anchors at its position in seconds, the project is recompiled for the
  new rate, the plugin is deactivated and activated again, and a new stream starts.
- **CLAP** is hosted directly on `clap-sys` (`clap_host.rs`, about 300 lines): main-port
  stereo audio, parameter events, latency query. No GUI, state or notes.
- **Recording.** The output callback publishes "transport position X will be heard at time
  T"; the input callback stamps each chunk with its capture time. The main thread joins
  the two to place the take.

## Results so far (MacBook Pro speakers, 48 kHz, 512-frame buffers)

Checked automatically by `cargo test`:

| Check | Result |
|---|---|
| Same 44.1 kHz material on 44.1 / 48 / 96 kHz engines | identical duration; pitch within 0.01 Hz; click position within 0.1 sample |
| 44.1 + 48 + 96 kHz sources summed on one engine | within −129 dB of the ideal sum |
| Rate change mid-playback (44.1 → 96 kHz) | position, pitch and waveform continuous |
| Real-time kernel error against an ideal sine | −88 to −102 dB |
| Offline kernel error | −101 to −126 dB; a 30 kHz tone leaves −141 dB on a 44.1 kHz engine |
| CLAP plugin: transparent at gain 1, exact at 0.25, keeps state across a rate change | pass |
| Plan swap between blocks; seamless loop | pass |
| No allocation while processing (debug build, live device and tests) | pass |

Measured on the live device, silent (gain 0):

| Load | Engine load | Worst callback |
|---|---|---|
| 3 tracks | 3% | 0.4 ms of 10.7 ms |
| 30 tracks | 22% | 3.7 ms |
| 99 tracks (66 of them resampled) | 32% | 9.5–11.4 ms, in the first callbacks only |

Offline render: 3 tracks at 51× real time; 99 tracks at 2× with the 64-crossing kernel.

Loopback latency, measured by hand at 48 kHz with 512-frame buffers, each repeated four
times with results within 0.1 sample:

| | Measured round trip | Device reports | Residual |
|---|---|---|---|
| MacBook Pro speakers → microphone (through air) | 1714 samples (35.7 ms) | 293 | +1421 samples (+29.6 ms) |
| Helix Floor, 1/4" out → guitar in (cable) | 209 samples (4.4 ms) | 301 | −92 samples (−1.9 ms) |

- The measurement repeats to a tenth of a sample, so placing a take from callback
  timestamps is precise.
- No device's own figure is right: the built-in pair hides about 30 ms, the Helix
  over-reports by about 2 ms. B-7 needs a measured offset stored per device pair.
  *Corrected 2026-12-22:* the "device reports" column is cpal's sum, device latency and
  safety offset. The stream latency, which it leaves out, holds those 30 ms (1439 frames on
  the microphone), and the timestamps have the safety offset already. Device and stream
  latency give 1683 samples for the built-in pair. The Helix is still to be read this way.
- `cpal` builds its capture and playback times by adding one buffer on each side to the
  callback timestamp. Used as given, the Helix take lands 1116 samples early, which is the
  −92 above plus two 512-frame buffers. The real engine should work from the callback
  timestamp and the device latency itself, so that the stored offset does not depend on
  the buffer size. Confirmed on the Helix with `--buffer 128`: the round trip stayed
  at 209 samples while the residual with `cpal`'s timestamps moved to −348, exactly two
  128-frame buffers below −92.

Checked by hand and found to work: the sound of the demo, `rate`, an outside rate or device
change, `rec` and `latency`. Not tried: a third-party plugin.

## Findings for the real engine

- An own position-based resampler is small and good enough; `rubato` is not needed.
- Raw `clap-sys` hosting is manageable. A wrapper crate is optional.
- `cpal` 0.18 sets the device rate when asked. Its capture and playback timestamps include
  the buffer size on each side and should not be used as they are (see the latency results).
- The first callbacks are the slow ones (cold memory): at 99 tracks one of them overran
  once in three runs. The real engine should pre-roll a block before the stream starts.
- The callback thread does not join the system audio workgroup, so load figures do not
  scale linearly with track count (light loads run on slower cores). Worth fixing before
  judging multi-core performance.
- Single-threaded, unvectorised: 99 resampled tracks fit, without much room. The offline
  kernel is slow at that size.

## Not in the spike

Disk streaming (sources are in memory), crash-safe recording, input monitoring, plugin delay
compensation, plugin windows and state, VST3 / AU, MIDI, multi-core processing, fades, and
duplex or aggregate devices (input and output are two independent streams here).
