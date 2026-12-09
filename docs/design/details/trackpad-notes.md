# Trackpad notes

Builder details for the design page's `#trackpad-notes` (Fingers on the trackpad play any MIDI track, in key). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

16d · Trackpad notes

## Fingers on the trackpad play any MIDI track, in key

What [Trackpad drums](trackpad.md) does for a kit, for notes and chords: the trackpad cut into pads that play only the song's key, so there is no wrong note. Unlike a drum, a note lasts as long as the finger stays, and the finger moving while it is down shapes it.

as built 2026-12-09, but see “As built” below

Try *Trackpad notes: strip*, *chords* and *step input* above. A press stands in for a finger (louder in a pad's middle); hold it and move up for the mod wheel, or slide sideways along a row for the next note. The mock sounds a plain synth; the app plays the track's own instrument.

### Where it comes from

- **Figure** (Propellerhead, iOS, 2012): bass and lead each have one big box where left to right is the pitch, kept in a preset scale with an adjustable range, and up and down is a sound parameter; holding a finger plays a rhythm chosen on its Rhythm wheel ([Cult of Mac](https://www.cultofmac.com/news/figure-music-making-app-brings-out-the-unknown-composer-within-review), [MusicRadar](https://www.musicradar.com/news/tech/propellerhead-software-figure-ios-app-hands-on-review-538280), [Ask.Audio](https://ask.audio/articles/review-propellerhead-figure-for-ios)). Taken here: pitch across, in key; a held finger shapes the sound; holding can make a rhythm.
- **Grid controllers** (Push's in-key mode, Launchpad, LinnStrument): rows a fourth apart so a shape plays the same chord or line from any pad, the root pads lit, and the same note found in several places. Taken here as the *Fourths* layout.
- **What the trackpad adds** over both: the drums' spike found that the private framework gives every finger's place and contact about 100 times a second with no click. For drums only the landing counted; for notes the rest of the touch counts too: how long it stays, where it moves, how hard it presses on.

### The view

- **The same Trackpad button**, in the Piano roll's line, with *Fingers play* and *Pointer* after it (`trackpad.view`, now on any MIDI track; the palette has *Play notes on the trackpad*, found by scale, chords, figure). The body holds the pads, the settings and the roll, as the Drum grid's view does. Esc, the pointer state and the held pointer are as for the drums.
- **The key is the song's**: the one in force at the playhead, as the Key lane and the Piano roll's lit rows have it, so a key change in the song changes the pads as it plays past. Without a key: C major, and the view says so. No scale to set here: change the key in the Key lane.
- **Pads**, four ways (each played in the mock):
  - *Strip* (the first): one row, the scale from the root to the root an octave up, 8 wide pads in a seven-note scale. Figure's box; the easiest to play a line on.
  - *2 octaves*: the near row the scale, the far row the same an octave up.
  - *Fourths*: 6 × 4, each row three scale steps above the one nearer you (a fourth). The most notes, shapes that carry; for playing on it as on a grid controller.
  - *Chords*: a column per step of the scale, the near row its bass note an octave down, then its triad, then its seventh, built from the key's own notes (Em, F♯dim, G … in E minor). The thumb takes the bass, a finger the chord.
- **Each pad** names its note and octave, or its chord; the root pads are tinted in the track's colour; a held pad is lit, brighter the louder, while the finger stays.
- **From** − +: the octave of the lowest pad (a bass track starts at 2, others at 4).
- **Kept with the track** (layout, octave, what holding and moving do): a bass and a pad track keep theirs. How hard is yours, in Settings › Trackpad, shared with the drums.

### Playing

- **A finger lands**: the pad's note (or chord) starts, at the velocity of the contact, as a drum hit does. **It lifts**: the note ends. Recorded as a keyboard's notes are, on an armed track while recording; stopped without Step input it only sounds.
- **Moved up while held**, from where it landed, a pad's height for the whole range: *Mod wheel* (the first), *Bright* (CC 74), *Bend* (up to 2 semitones; back down when it returns), or *Off*. Recorded into the item's controller lane, as a keyboard's wheel is.
- **Slid along a row** (single notes): the next pad plays, legato, the old note ending as the new starts; a glide is the instrument's portamento. A chord stays where it landed.
- **A held finger**: *Sustains* (the first), *Repeats* its note on the Editor's grid in time with the song (Figure's rhythm), or *Arpeggiates* a chord's notes up one per step. Repeats and arpeggios are written as the notes they played, never as a setting: the part is plain MIDI to edit.
- **Step input**: as for the drums, every finger down together is one step, a grid step long, and the cursor moves on when every finger has lifted. So a chord can be made from a Strip a finger at a time.

| Input                                          | Does                                                                          |
|------------------------------------------------|-------------------------------------------------------------------------------|
| A finger lands on a pad                        | Its note or chord starts, as loud as the finger lands.                        |
| The finger stays                               | Holds it; or repeats or arpeggiates it on the grid, as chosen.                |
| The finger moves up or back                    | The mod wheel, brightness or bend, as chosen.                                 |
| The finger slides into the next pad of its row | That note, legato (not in Chords, not with Step input).                       |
| The finger lifts                               | The note ends; with Step input, once every finger is up, the cursor moves on. |
| Esc                                            | Gives the trackpad back (Pointer), as for the drums.                          |

**Decided here**

- Built into Moody straight away, all four layouts, without a spike first (Beer, 2026-12-09).
- Still for hands to say, on the real trackpad: how far up is the whole range (a pad's height now), whether sliding across rows should play, and whether pressing in harder should send pressure (not built).

**As built (2026-12-09), and where it differs from the above**

- All of the above is there. *Pointer* is the second button where the drums have *Set pads*; a click on a pad sounds it in both states.
- A held finger may wander an eighth of its pad's height before it moves anything; the highest of the held fingers is what is sent, and it goes back to rest (0, or the bend's middle) when the fingers lift.
- Repeats and arpeggios are timed on the trackpad's own frames (about 100 a second) against the song's beat and the Editor's grid: within about 10 ms of the grid, not sample-exact. The take's quantise straightens them; an exact arpeggiator would live in the engine.
- Recorded: the notes held as long as the fingers stayed, a slide as the next note starting where the last ends, the mod wheel, brightness or bend as the item's controller events.
- Not tried on a Mac yet by the build itself: the rig feeds frames as the framework gives them.

**Open**

- Per-note expression (MPE): each finger its own bend and pressure, on a channel of its own. Only instruments that take MPE would hear it; Moody's MIDI is one channel at a time ([\#channels](#channels)).
- A key that is not in the song (a borrowed chord, a blues note): a *Chromatic* strip, 13 pads, is easy to add.
- A track with no instrument: a small synth of Moody's own would let the pads sound out of the box, as the drums ask for a kit.

**Built**

- **Fingers, not hits** (`moody-ui/src/trackpad/mod.rs`): the frames already carry each finger's id, place and size; beside `Pads::frame`'s hits comes a finger's life: landed (after the listen window, with its velocity), moved (its height above where it landed, sent when it changes a step of 127), slid into another pad, lifted. The rig feeds frames and asserts: a held finger gives one note as long as it stays; moving up gives rising CC 1 and nothing else; a slide gives the next note's on before the old one's off; a resting finger that never landed in the window never sounds.
- **To the engine**: `TrackpadIn::send` already takes any three bytes, so note-offs, CC and bend go the same way; nothing new in the engine. Repeats and arpeggios are made on the UI side, on the engine's beat clock, as notes.
- **The view**: `editor/trackpad.rs` on a Piano roll; the pads from the key at the playhead (`moody_model::key`); the layouts in `kit/trackpad.rs` (a pad with a note's name, a chord's, the root's tint); the settings kept on the track. In the table of gestures, the Pointer state's click on a pad (sounds it).
- In the mock: `mock/23-trackpad-notes.js`, the three states above.

**In the code**

- Built: `NotePads`, `NoteLayout`, `Held`, `Moves` in `crates/moody-model/src/pads.rs` (on `TrackProps::pads`), the action `track.set_pads` in `moody-core/src/midi.rs`; `Notes`, `Clock` and a finger's life in `moody-ui/src/trackpad/mod.rs` (`DEAD` 0.12, CC 1 and 74); `Plays` and the notes' settings in `editor/trackpad.rs` (`trackpad.octave`, `trackpad.held`, `trackpad.moves`); a pad's octave, the root's tint and the moved bar in `kit/trackpad.rs`. Tests: `moody-ui/tests/it/trackpad_notes.rs` and the detector's own.
- Used as built: `TrackpadIn` in `moody-engine/src/midi_io.rs`, `Scale` in `moody-model/src/key.rs`, step input in `editor/step.rs`.
