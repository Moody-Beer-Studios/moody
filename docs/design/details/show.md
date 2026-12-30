# A show's files

Builder details for the design page's `#show` (the stems, the click and the pedals' MIDI of a song for a live player, counted in
together and checked; issue #426). Proposed 2026-12-29; one MIDI file for all devices decided the same day. The engine and `moody render` have it; the window's part waits for the
decision. Mock part `window-layout/mock/59-show.js`, demos `show`, `showcues`, `showwrong`, `showdone` and `showbad`.

## In the code

- **The count-in**: `Settings::count_in` (0 to 4 bars; a preset writes `count_in`), `Planned::count_in`,
  `moody-engine/src/render/countin.rs`. Whole bars in the signature and at the tempo the range (or an arrangement's first section)
  begins with, before every file of the job. The rest of the file is what it is without one, to the bit: the count-in is made
  apart, from a small song of the click tracks alone through the same mix, and written first. It has the click's own sound, level,
  pan and Moody's own fx; a plug-in on the click is not in it. Beats only, the first an accent. A stem without a click is silent.
- **In a `.mid`** (`midifile::song_of`): the notes later by as much, a *Count-in* marker at 0, and what the controllers and the
  program are when the music starts, a change on its first beat too, sent at 0.
- **One `.mid` for all devices**: `Settings::one_mid` (off unless set; a preset writes `one_mid`), `FileKind::Devices`. Tracks that
  only play to hardware write no `.mid` of their own then; each range gets one, `{source}` = *MIDI*, with every such track at or
  under a ticked source (the master: all). `smf::Song::to_player` writes it as format 0, one chunk, the tracks' names left out.
  The channel is the one of the track's MIDI output. Every other `.mid` stays format 1.
- **What a pedal gets**: `Job::cues` (`render/show.rs`), from what the `.mid` holds: a `Cue` has its time in the file, its bar,
  its section, its track. Events of one controller less than 0.25 s apart are one.
- **The routing**: `Job::notes` (`NoteKind`): a silent stem, a count-in nobody counts, the click in another file, a track in none
  of the files or in two, no program at the start of a `.mid`, two devices on one channel of the one `.mid`.
- **Reading back**: `Job::check` (`render/verify.rs`): each file of a range as long as the others and no shorter than the range, not
  silent where it has something to play (`has_to_sound`); a click track's clicks at the count-in, the start and the first click of every section within 3 ms (WAV; a FLAC's length
  is read from its header, an MP3's is allowed the encoder's padding); a `.mid`'s length, sections and first cue.
- `moody render --count-in 1 --check` and `--cues`. `--check` fails a file that is not right, and leaves it where it is.
- **The Idoru P-1**, which Beer's band plays from (its support pages, 2026-12-29; not tried on one): up to six WAV files, 16 bits at
  44.1 kHz only; one format 0 `.mid` a song, its tempo read from it; names of `a-z A-Z 0-9` and `!@#$%^_=+-&()`. Its sync between
  two units may use channel 16.
- Tests: `moody-engine/tests/it/show.rs`, `moody/tests/render.rs`.

## To build

- The columns of Render's table as wide as their names (at least a tick, 6 px at each side), the sources' as wide as the longest
  (at least 110 px): seven stretches fit where three did. The app has `COLUMN_W` 84 and `NAME_W` 180 (`moody-ui/src/render.rs`).
- The *Count-in* row; *Devices* (*One .mid*, *One each*), the one file's line naming its devices and their channels; *Files* and *Pedal changes* over the output column, with the device map's names; the notes in the box
  `#rendermissing` has, each with what helps (*Unmute*, *Tick*, *Show*); the check's line under a job, and its reason on a file.
- The check runs after every render of more than one file.
- The *Show* preset: `all-stems` and `click` over the song, WAV, 16 bits, 44.1 kHz, `one_mid = true`, `count_in = 1`,
  `missing = "stop"`. A track that plays to hardware writes its `.mid` in any preset.
- `Job::check` reads whole files: on a thread, not in a frame.
- The rig should assert: the row is kept in a preset; a click on a change moves the playhead; *Unmute* takes the note away; the
  files of the Show preset are those of `moody render` with it.
