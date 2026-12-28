# Render says what is missing

A proposal on the design page, `#rendermissing` (2026-12-28, issue #418). Mock part
`window-layout/mock/54-rendermissing.js`, demos `rmiss`, `rmissask`, `rmissone`, `rmissstop` and `rmissmidi`.

## In the code

- `Job::missing` (`moody-engine/src/render/missing.rs`): what the files of a job would do without, each
  (`Missing`) with why, the tracks that use it, whether the master does, and the files it is heard in. Only
  what is heard: what mute and solo let through, what is not bypassed, frozen or outside a file's range; nothing for a
  `.mid`. A stem without its fx misses only what may be its instrument.
- `Plugins::missing_in(&job)` asks it with why a plug-in cannot run.
- `moody render` tells what is missing and goes on; with `--strict` it fails before it writes.

## To build

- The list at the top of the panel's third column, for the ticked cells and the settings as they are. It is asked again when
  the ticks, the settings, the project, the media or the plug-ins change, not every frame.
- *Find…* starts Media files' look for that file, *Show* selects the plug-in's track.
- *Render* with something missing asks in the same box. *Render with preset…*, *Render master* and the other commands
  open the panel with the question.
- `Settings::missing` (*Ask first*, *Don't render*), in a preset as `missing = "stop"`. `moody render` with such a
  preset is strict.
- The rig: a render with a missing recording writes nothing until it is answered, and then writes; unticking the
  source takes the line away; *Only .mid* has no list; *Don't render* holds from the panel and from a preset.
