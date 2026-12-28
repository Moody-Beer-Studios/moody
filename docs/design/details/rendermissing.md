# Render says what is missing

On the design page, `#rendermissing` (decided 2026-12-29, issue #418). Mock part
`window-layout/mock/54-rendermissing.js`, demos `rmiss`, `rmissask`, `rmissone`, `rmissstop` and `rmissmidi`.

## In the code

- `Job::missing` (`moody-engine/src/render/missing.rs`): what the files of a job would do without, each
  (`Missing`) with why, the tracks that use it, whether the master does, and the files it is heard in. Only
  what is heard: what mute and solo let through, what is not bypassed, frozen or outside a file's range; nothing for a
  `.mid`. A stem without its fx misses only what may be its instrument.
- `Plugins::missing_in(&job)` asks it with why a plug-in cannot run.
- `moody render` tells what is missing and goes on; with `--strict` it fails before it writes.

- The panel (`moody-ui/src/render/missing.rs`): the list under the *Render* button and over the names, for the ticked
  cells and the settings as they are. It is asked again when the ticks, the settings, the project, the selected range, the
  offline files or the plug-ins change (`Of`), not every frame, and not while audio is still being read. A line is 48 points;
  the list takes at most 60 % of the column and scrolls.
- *Find…* runs `media.find_file`, *Show* selects the plug-in's first track and brings its row into sight.
- `start_render` asks (`ask_missing`) with what is missing at that moment, whichever command it came from. The question of
  what is ticked follows the ticks; that of another command names it (*Master: 3 things are missing*) and goes when they
  change. `render.anyway` and `render.not` are the answers.
- `Settings::missing` (`WhenMissing`), in a preset as `missing = "stop"`. `moody render` with such a preset is strict, and
  so is a plug-in that turns out not to load once the render runs.
- Tests: `moody-ui/tests/it/render_missing.rs`, `moody/tests/render.rs`.
