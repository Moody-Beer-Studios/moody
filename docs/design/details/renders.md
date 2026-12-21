# Render: dry stems, normalize, the file you made

`#renders` on the design page, decided 2026-12-21 (proposed 2026-12-10). Beer, rendering stems: no way to choose fx on or
off for stems; is it only 1×; REAPER shows the rendered waveform; a normalize control would help.

**Speed (engine, built 2026-12-10).** A render never waited for real time: the graph runs block after block
on its own thread (`render/run.rs`). What held it back on a Mac was its class: the render's thread, its
workers and the helpers of its own plug-in copies ran in `QOS_CLASS_UTILITY`, which Apple silicon keeps on
the efficiency cores. They now run user-initiated, still below the window and far below the audio
(`render_class`; `MOODY_RENDER_QOS=utility` brings the old class back to compare). `moody render` ends with
*rendered in X s: N× real time* (`Progress::speed`, `RenderTask::speed`).

**Proposed**

- **Stem fx**, a row after Plug-ins: *On* (first) · *Off*. Off renders each stem without the fx of its own
  track's chain and of the tracks under it; an instrument is no fx and plays; fader, pan and sends stay. The
  master, and a stem through the master, keep the master's fx. A preset writes `stem_fx = false`; `moody
  render --dry-stems`.
- **Normalize**: *Off* · *Peak* · *Loudness*, with a typed target (−1.0 dBTP, −14 LUFS). With stems ticked,
  *Stems as a set* (first: one gain for the files of a range, the loudest meets the target, so they still add
  up) or *Each file*. Loudness never lifts a true peak past −1 dBTP: the gain stops there and the file says
  *held by the peak*. Normalizing needs the whole file before its gain is known: a pass renders into float
  files in the hidden `.part` place, measured as they are written (as `Reading` is now), then each is scaled
  and encoded (dither after the gain). A preset writes `normalize = "peak:-1"` / `"lufs:-14"`, `normalize_set`.
- **The file you made**: each written file in the job's list gets a waveform 26 px high across the output
  column (min/max per column, the accent at 70 %, red where a sample is at or over 0 dBFS), its LUFS, its true
  peak (red over 0, over −1 for MP3) and the gain Normalize gave it. The peaks are taken while the file is
  written (a column per 1/300 of its length), so no file is read back.
- **The waveforms are the progress** (Beer, 2026-12-10): while a job runs, each file of the pass being
  rendered draws its waveform in from the left as its frames are written (the column peaks sent to the window
  with `Progress`), a line at the edge, the time written under it; files of later passes wait with their
  names only. The job's line keeps the percentage. The master and stems of a range draw in together, since
  one pass writes them.
- **Clips while it renders** (Beer, 2026-12-21): a column of the waveform whose peak reaches 0 dBFS draws
  red with a 3 px mark over it, the file's line names the clips (*2 clips: 0:12, 1:34*, three times at most,
  a clip being a run of clipped columns), and the job's line counts them over all its files.
- **A job's speed**: its line reads *45 % · 26× real time* while it runs and *done in 7.4 s · 27× real time*
  after (seconds of sound written a second, over all its files).

**To build**, each step useful alone

1. **Speed in the job's line** (`render.rs` `draw_output`, from `RenderTask::speed`). The rig asserts the
   text with `texts_in` once a job is done.
2. **Stem fx** (`Settings::stem_fx`; `Job::heard` or the plan: bypass the fx of the stems' tracks and those
   under them, not instruments). The engine's tests: a stem with fx off equals the stem of the same track
   with its chain bypassed by hand; the master render is unchanged; an instrument still plays.
3. **Normalize** (`Settings::normalize`, two steps in `render_pass`: write float, then scale and encode). The
   tests: peak lands within 0.05 dB of the target; LUFS within 0.1 LU; *as a set* keeps the stems' sum equal
   to the master bus times one gain; held by the peak when loudness would pass −1 dBTP; dither after gain.
4. **Waveforms** (peaks gathered in the writer beside `Reading`; drawn in `draw_output` with the kit's
   colours). Look at it with `rig.look_at` on the output column; assert the clip columns on a file that clips.
- The mock's states: *Stem fx off, normalize to a peak*, *A job, and how fast it goes*, *What it wrote:
  waveforms*, *Each file to −14 LUFS* (`mock/25-renders.js`).

**In the code:** `crates/moody-engine/src/render/run.rs` (`render_class`, `Progress::speed`, `render_pass`,
`Reading`), `crates/moody-engine/src/render/mod.rs` (`Settings`), `crates/moody-plugins/src/render.rs`
(`RenderTask::speed`, `headless`), `crates/moody-plugins/src/remote/shm.rs` (`background`),
`crates/moody-ui/src/render.rs` (`setting_rows`, `draw_output`).
