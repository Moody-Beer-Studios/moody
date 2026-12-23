# Render, click and Media files

Builder details for the design page's `#panels` (A matrix, a row of bars and a list of files). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

19 · Render, Click, Media

## A matrix, a row of bars and a list of files

Each is one screen with no dialogs behind it. Render and Media files are windows of their own (as built 2026-11-27, [Panels](lower.md)); the click's bars are a view of the Editor (as built 2026-12-01, [Panels](lower.md)). What is in them does not change.

contents, and Render and Media files in windows: as built the click's bars in the Editor: as built 2026-12-01

⌘3

### Render

A matrix, the settings, and the files. A tick in the matrix is one file: a source down the side (Master, then the track tree), a stretch along the top (Song, Selection, each section, each arrangement).

click.panel

### Click

In the Editor: the bars of the click region it shows, side by side. Each click is a column filled to its level: accent, on the beat, between beats, or silent.

media.panel

### Media

Every file the project uses, with its length and where it is: in the project, outside it, or offline and why.

- **Render's settings** are rows of small buttons, never menus: format, bits, rate, dither, stems before or through the master, channels, whether a `.mid` is written too, plug-ins reused or loaded as own copies, the tail, and the name as a pattern of tokens (`{project} {source} {range} {date} {rate} {bits} {format} {n}`). Presets load and save them.
- **Render's third column** shows the names exactly as they will be written, and says in red why a tick cannot be rendered. Under them are the jobs, newest first: a bar, *2 of 5*, then each file with its loudness (red over 0 dBTP) and *Reveal*.
- **In the click's bars** a bar with a pattern of its own has an accent outline and number, the bar under the playhead is lifted, and each bar has 1 to 4 clicks a beat. A drag sets levels and snaps to the four kinds; ⌘ gives any level. Over the levels is a pitch lane ([A pitch for each click](clickpitch.md)).
- **In Media files** *Relink…* looks for missing files in a folder and *Collect into project* copies in what lies outside. A file or folder dropped on the panel relinks; dropped on the lanes it is imported.
- An offline file never stops the project opening. Its items are hatched, the status line says *X is offline: File › Media files relinks it* and, while Media files is closed, *2 offline*, which opens it on a click. This window is where it is mended; it does not open by itself. Opening, Moody looks near the project for it and offers what it finds ([Info and missing files](info.md)).

### MP3 as built

- **MP3 is a third button in the Format row:** *WAV · FLAC · MP3*. Choosing it changes only the rows that mean something else for MP3, so the panel keeps its shape and nothing moves but those rows.
- **Bits becomes Bitrate:** *128 · 192 · 256 · 320*, in kbps, 320 lit by default. Constant bitrate only at first: every player seeks in it, and its size is known before the render.
- **Rate offers Project, 44.1k and 48k.** MP3 holds no more than 48 kHz, so in a project recorded at 88.2 or 96 kHz *Project* reads *Project (48k)* (44.1k for 88.2) and the render is at that rate.
- **Dither goes away** while MP3 is chosen: the encoder takes the float mix, nothing is rounded to integers. The row comes back with WAV or FLAC, with what it held.
- **Each file's line under the job** gives the loudness and true peak of the MP3 decoded again, not of the mix before it: encoding can raise the peak by a dB or more. Over −1 dBTP the peak is red, as over 0 dBTP for WAV and FLAC.
- **Names and presets:** `{format}` gives *mp3* and `{bits}` gives *320k*. A preset writes `format = "mp3"` and `bitrate = 320`; `moody render --format mp3 --bitrate 320` takes the same.
- **Not in the first step:** variable bitrate, and tags (title, artist, artwork). Either is a row added later without moving these.

**In the code**

- `moody-engine/src/render/encode.rs`: `mp3` writes the frames through `rusty_mp3` (Apache-2.0, pure Rust) and the Info tag over its placeholder at the end; `measure_mp3` reads it decoded again, the codecs' delays left out. `render/mod.rs`: `Format::Mp3`, `BITRATES`, `MP3_BITRATES`, `Format::rate_for`, `Settings::bitrate`.
- `moody-ui/src/render.rs`: `setting_rows` (Bitrate for Bits, no Dither, rates the format holds, *Project (48k)*); a file's peak is red over −1 dBTP when it is an MP3. `moody render --format mp3 --bitrate 192`.
- The rig asserts it in `tests/it/render.rs` (`mp3_swaps_bits_for_bitrate…`); the engine's tests that every bitrate decodes to its length to the sample, its pitch and level, the same bytes twice; the listening pack has *listen-mp3*.

### The click and its regions as built

- **The click is a track** whose items are click regions. C with no click track adds one at the top, with one region from the start to the song's end and at least 64 bars; after that C mutes and unmutes it. *Edit the click per bar* with no click track adds the same track muted (`click.add_track`), so its bars can be set while the click is off.
- **A region** is an item: it is moved, trimmed and split like one. It has a pattern: clicks a beat (1 to 16), which are accents, and a sound (beep, block or rim). *Add click region* puts one of 8 bars at the playhead's bar on the selected track.
- **The panel's line:** *Click*, *bars 1–64*, the sound as three buttons, *Per beat* as four (1 2 3 4). Changing the clicks a beat clears the accents.
- **Under it,** every bar of the region side by side, at least 76 points each, scrolled by the wheel. A bar has its number at the top (with the signature where one begins) and its own four *per beat* buttons at the foot.

| In a bar                      | Does                                                                                                                                                                                 |
|-------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Press or drag over its clicks | Sets each click passed to accent (1), on the beat (0.6), between beats (0.3) or silent. ⌘ gives any level, in twentieths. One undo step a drag; a drag stays in the bar it began in. |
| One of its 1 2 3 4            | That bar's own clicks a beat.                                                                                                                                                        |
| Click its number              | Places the playhead on that bar.                                                                                                                                                     |
| Double-click its number       | The bar goes back to the region's pattern.                                                                                                                                           |

**In the code**

- `crates/moody-ui/src/clickedit.rs`: `TOP_H` 22, `BUTTON_H` 16, `MIN_BAR_W` 76, `BAR_GAP` 6, `BEAT_GAP` 4, `SPLITS`, `CLICK_LEVELS`. `moody-model/src/click.rs`: the pattern, `MAX_SUBDIVISION` 16.
- `render.rs` and `panel.rs` (`SETTING_H` 18): Render; `setting_rows` builds its rows, `Format::depths` narrows Bits. `moody-engine/src/render/encode.rs`: the encoders, `render/mod.rs`: `Format`, `RATES`. `moody-model/src/arrangement.rs`: `MAX_REPEATS` 99.
