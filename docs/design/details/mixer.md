# Mixer and Path

Builder details for the design page's `#mixer` (What the timeline shows, or the path of the selection). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

5 · The mixer

## What the timeline shows, or the path of the selection

Logic's mixer has Single, Tracks and All. Path is Moody's Single, and with folders as buses it is even more useful.

strips, detail column, monitor strip: as built Path: as built its two buttons, the master only when reached: as built

default · as built

### Shown

The strips of the tracks the timeline shows. Hide a track and its strip goes too.

the new one

### Path

The selected tracks and everything their sound goes through: the folders above them, the tracks they send to, and so on from each of those, then the master if any of it reaches it. Each extra strip is tagged *folder* or *send*. Several selected tracks show their paths together.

- Two buttons at the start of the mixer's line (`view.mixer_shows`), kept per project in the view state and in a layout. No key by default; the palette has them.
- Path follows the selection as it was last changed outside the mixer. Clicking or dragging a strip in Path selects its track, but the mixer is not redrawn under the pointer. A track with outputs of its own ends its path there.
- **A strip is fixed,** top to bottom: EQ thumbnail, fx, sends, output, pan, buttons, fader, level and name. The existing rule for a short zone decides what folds first. *Wide strips*, half as wide again for longer fx names, is a tick in the mixer's menu and in *Settings › Appearance*.
- **The fader and the meter are one column.** as built The level fills the fader's travel, a bar for each channel, green and the hot colour above −6 dB, with the peak held as a line across its bar and the clip mark above the travel. The handle is a line two points high across it with a grip either side, outside the bars, so it covers two points of the level and no more; it lights in the text's colour under the pointer while nothing is held, and in the accent while dragged. The scale beside it reads both: where the handle stands is the gain, where the bars end is the level. A strip's column is 30 points wide, its scale 14 wide at its left with a gap of 4, the two centred in the strip. A press anywhere on the scale or the column takes the handle (the meter no longer selects the track; the name and the gaps do). The monitor strip, which has no meter, keeps its groove and cap. Its name stands on the same foot as the other strips' (a line over a tint, `mixer::draw_name_ground`), in the dim ink, and in the solo colour while the section changes what is heard.

**Decided here**

- **One list of hidden tracks.** This page had three things deciding which strips are there: the timeline's hiding, a second eye for the mixer alone, and a mode *All* that ignored both. Now hiding is hiding, and Path is the one other view.
- **What that costs:** a click or guide track that is shown has a strip. To look at a hidden track's strip, show the track (the track list, or ⌃0 for all).
- **Dropped with the customise sheet:** ticking and ordering a strip's sections, and the three strip presets.

**To build**

- **Built:** the action `view.mixer_shows` with *shown* and *path*, in the palette and the View menu and kept in the view file; the strips of the path in track order, hidden tracks too, each extra one tagged *folder* or *send*; the line that says to select a track when none is.
- **Built:** the fader and meter column: `crates/moody-draw/src/kit/fader.rs` (`Fader::draw_column`, `COLUMN_W` 30), `mixer/layout.rs` (`strip_layout`; `SCALE_W` 14 and `SCALE_GAP` 4 in `mixer/mod.rs`), `mixer/draw.rs` (`draw_fader`).
- **Built:** an fx and a send in a strip each stand on a ground of their own, 17 high in rows of 20, as the lists of the headers and the inspector have them (`kit::button::slot`, `SLOT_H`; `ROW_H` in `mixer/mod.rs`). A bypassed fx keeps its circle, open and yellow, and has its name struck through. A send is *→ Room −12.0* with its level as a line 2 high along the slot's bottom; a strip with none says *+ send*. Each section is as tall as the fullest strip's, so that the sections line up. The EQ thumbnail is drawn in the track's colour (`fxview.rs`, `draw_eq_thumbnail`). The monitor's fx are the same slots (`audio.rs`).
- **Built:** the strip's pan is the knob (`Knob::Strip`, ring 18, 22 high, centred), turned up or right as the header's: `mixer/layout.rs` (`PAN_H`, `PAN_W` in `mixer/mod.rs`), `mixer/draw.rs`, `mixer/press.rs`.
- **Built:** a parameter's row fills its bar in the text's colour, and in the accent while it is dragged (the value too); it lifts under the pointer, the name going from dim to the text's colour. An EQ band's heading has a dot like its handle and a rule in its colour: `kit/param.rs`.
- **Built** (2026-11-28, `window::mixer::a_double_click_on_a_strips_name…`): a double click on a track's name at the strip's foot edits it, in the strip and in its header at once, as a double click on the header's name does: *Return* keeps it, *Esc* leaves it, a press elsewhere keeps it. In a gap of the strip it stays two clicks.
- **As built:** in Path the master's strip is there only when something on the path reaches it: a track at the top with no outputs of its own. A track that goes to outputs of its own shows alone, and with nothing selected there are no strips at all (`window::mixer::in_path_the_master_is_a_strip_only_when…`). Path in a layout is built too: a layout keeps what the mixer shows. The two buttons are built, *Shown* and *Path* at the start of the mixer's line ([Panels](lower.md)), which also says whose path it is. *Show its path in the mixer* is built as a line of a track's and a strip's menu (`view.show_path`), in the View menu too.
- The rig asserts (`window::mixer::path_shows…`): with Guitar Left selected and Path chosen, the strips are Guitars, Guitar Left, the track it sends to and Master, in that order; selecting a strip in Path leaves the strips as they are.
- In the mock: the chip *Mixer: path of Guitar Left*.
