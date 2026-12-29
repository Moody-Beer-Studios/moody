# A headphone mix for each musician

Builder details for the design page's `#cues` (a mix a musician, each the main mix but for the levels moved in it; issue
#427). Decided 2026-12-29, as drawn, and built. Mock states *Two mixes*, *The
interface is unplugged*, *Listening to the drummer's* and *The first one* (`window-layout/mock/58-cues.js`).

## What was there

A track could already play to outputs of its own (T-5), and sends before the fader into such a track made a mix by hand. What
that lacked: a send from every track for every musician, and again for each new track; a solo changed the headphones too; and
with its outputs gone the mix came out through the master, on top of the main mix. So a mix is not a track with sends but a thing of the
project's own, built from the same parts of the engine.

## How it plays

- A mix is a sum of the top-level tracks. A track without a level there is taken after its fader, so it moves with the main
  mix, automation too. One with a level of its own is taken before its fader, at that level, with its pan as it is set (not
  as it is automated). Going from one to the other glides, never both at once.
- A track with outputs of its own is not in the main mix, so it is in a headphone mix only at a level of its own.
- In a folder a track is heard through the folder. A level of its own there is added to that, before the folder's fx.
- A muted track is out of every mix. The mix's own level and mute glide as well.
- Not reached by the master's fader and fx, the monitor section, its fx, or a reference. As late as the main mix, so both play in time.
- **A solo** leaves a track that is not soloed playing for the headphones alone: its meter goes on, and its sends reach only
  tracks that are left out as well. Two sums are shared and so change in the headphones too: a folder with a solo inside it,
  and a reverb or other bus that a soloed track sends to, which then has only what is soloed.
- **Outputs that are not there**: silent. Never through the master.
- **Listening to a mix** puts it on the master's outputs in the main mix's place, through the monitor section, also when its
  own outputs are not there. The master's meter stays the main mix's.
- Never in a render: neither the mixes nor what they do to a solo.
- A track inside a frozen folder has no signal of its own, so what was added of it is silent until the folder is unfrozen.

## In the code

- `crates/moody-model/src/cue.rs`: `Cue` (name, output, level, mute, `levels`), `CueLevel` (`gain_db`: none is as in the
  main mix; `off`), `Cue::set_level`. `ProjectProps::cues`, changed by `Op::SetProject`; written only when there are any. A
  level of a removed track is passed over, so undo brings it back.
- `moody-engine/src/plan.rs`: `PlanCue`, `PlanCueSend`, `past_solo`. `processor.rs`: `cues_before`, `cues_after`, `hear_cue`.
- `Engine::hear_cue` and `heard_cue`: what is listened to is the engine's, not the project's.
- `moody-engine/tests/it/cues.rs`.
- `moody-core/src/cues.rs`: the actions `cue.add`, `cue.rename`, `cue.duplicate`, `cue.remove`, `cue.set_output`,
  `cue.set_gain`, `cue.toggle_mute`, `cue.set_level`, `cue.toggle_track`, `cue.reset`. A mix is named by its id or its name.
  `free_outputs` is the next pair that neither the master, a track nor a mix plays to. Tests in `moody-core/tests/it/cues.rs`.
- Duplicating a track copies its levels in the mixes (`actions/tracks.rs`). A template brings the mixes, without the levels of
  tracks left out (`templates.rs`); *Import tracks* leaves them out, as it is the other song's musicians they are for.
- `moody-ui/src/cuewindow.rs`: the window (`Lower::Cues`), `cue_layout`, a level's drag (one undo step, `Escape` puts it back),
  the name typed in place, `view.headphone_mixes`, `monitor.hear_cue`, `cues_not_there` (in `App::audio_notices`).
- `moody-draw/src/kit/level.rs`, `mix`: a level in a mix, by how it stands (`Stands`). `gestures/cues.rs`: the lines.
- *Phones*: `timeline/pinned.rs` in the monitor's row, `audio.rs` in the mixer's monitor strip.
- `moody-ui/tests/it/window/cues.rs`.

Not tried yet: an interface with more than two outputs, and people playing on it.
