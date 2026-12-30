# A show's files

Builder details for the design page's `#show` (the stems, the click and the pedals' MIDI of a song for a live player, counted in
together and checked; issue #426). Proposed 2026-12-29, decided as drawn 2026-12-30, and built. Mock part
`window-layout/mock/59-show.js`, demos `show`, `showcues`, `showwrong`, `showdone` and `showbad`.

## In the code

- **The count-in**: `Settings::count_in` (0 to 4 bars; a preset writes `count_in`), `Planned::count_in`,
  `moody-engine/src/render/countin.rs`. Whole bars in the signature and at the tempo the range (or an arrangement's first section)
  begins with, before every file of the job. The rest of the file is what it is without one, to the bit: the count-in is made
  apart, from a small song of the click tracks alone through the same mix, and written first. It has the click's own sound, level,
  pan and Moody's own fx; a plug-in on the click is not in it. Beats only, the first an accent. A stem without a click is silent.
- **In a `.mid`** (`midifile::song_of`): the notes later by as much, a *Count-in* marker at 0, and what the controllers and the
  program are when the music starts, a change on its first beat too, sent at 0.
- **One `.mid` for all devices**: `Settings::one_mid` (off unless set; a preset writes `one_mid`), `FileKind::Devices`. Tracks
  that only play to hardware write no `.mid` of their own then; each range gets one, `{source}` = *MIDI*, with every such track at
  or under a ticked source (the master: all). `smf::Song::to_player` writes it as format 0, one chunk, the tracks' names left out.
  The channel is the one of the track's MIDI output. Every other `.mid` stays format 1.
- **What a pedal gets**: `Job::cues` (`render/show.rs`), from what the `.mid` holds: a `Cue` has its time in the file, its bar,
  its section, its track. Events of one controller less than 0.25 s apart are one.
- **The routing**: `Job::notes` (`NoteKind`): a silent stem, a count-in nobody counts, the click in another file, a track in none
  of the files or in two, no program at the start of a `.mid`, two devices on one channel of the one `.mid`.
- **Reading back**: `Job::check` (`render/verify.rs`): each file of a range as long as the others and no shorter than the range,
  not silent where it has something to play (`has_to_sound`); a click track's clicks at the count-in, the start and the first
  click of every section within 3 ms (WAV; a FLAC's length is read from its header, an MP3's is allowed the encoder's padding); a
  `.mid`'s length, sections and first cue.
- `moody render --count-in 1 --check` and `--cues`. `--check` fails a file that is not right, and leaves it where it is.
- **The Idoru P-1**, the player this was drawn for (its support pages, 2026-12-29; not tried on one): up to six WAV files, 16 bits
  at 44.1 kHz only; one format 0 `.mid` a song, its tempo read from it; names of `a-z A-Z 0-9` and `!@#$%^_=+-&()`. Its sync
  between two units may use channel 16.
- **The window** (`moody-ui/src/render/show.rs`; the rows and the matrix in `render.rs`):
  - *Count-in* (`Control::CountIn`; a preset's 3 or 4 bars get a button of their own) and *Devices* (`Control::OneMid`), under
    *Preset*.
  - `Show::of` a job has the notes and the changes; it is made with the list of what is missing (`follow_missing`), when the
    ticks, the settings or the project change.
  - *Files* and *Pedal changes* are there while a `.mid` is to be written. The changes take the room of the names and the jobs. A
    row is its bar, its time in the file, its track, what is sent (the track's own names for its controllers, then its device
    map's) and its section; a click is `cursor.set`, to the start of the music for one in the count-in. Rendering shows the files
    again.
  - The notes, each a box with what helps: *Unmute*, *Tick* (for the ranges ticked; a folder nothing is ticked of is told as one),
    *Untick* (a track in two files), *Show*. A track left out, in two files or a click inside another file is told only of files
    meant to be played together: with a count-in, a click's file or a device's `.mid`. A single stem for a mix is not nagged
    about.
  - The check (`Check`) runs on a thread of its own after every render of more than one file that was not cancelled. Its line is
    right under the job's head, not under the files as drawn: with waveforms that is out of sight. One wrong file is named there.
    A file that is not right has a red dot and why under its name, and the status line says how many there are.
  - Render's table: a column as wide as its name (26 to 160), the sources' as their longest (110 to 260, at most 0.6 of the
    table).
- **The *Show* preset** (`Preset::builtins`): `all-stems` and `click` (left out where there is none) over the song, WAV, 16 bits,
  44.1 kHz, `one_mid`, `count_in = 1`, `missing = "stop"`.
- Its names are ones an Idoru takes (added after the design, 2026-12-30): `{project}_{source}_{range}` with
  `Settings::plain_names` (a preset's `plain_names`): accents dropped, a space is `_`, a sign it does not take `-`, a taken name `_2`.
  It has no button; the names are shown before the render, and stay plain when the pattern is typed anew.
- Tests: `moody-engine/tests/it/show.rs`, `moody/tests/render.rs`, `moody-ui/tests/it/render_show.rs`.
