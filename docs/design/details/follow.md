# Drums that follow a track

Builder details for the design page's `#follow` (A drum part made from another track's hits, set on a pad). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

16b · Drums that follow

## A drum part made from another track's hits, set on a pad

To get an idea down fast: pick a track that has the groove (a bass, a guitar take), and Moody writes a drum part on the drum track that hits where it hits, as busy and as hard as a point on a pad says, a point per section. The part is MIDI on the drum track, so the drum instrument already there plays it and the Drum grid shows every hit.

proposal 2026-12-06: nothing built

Try *Drums that follow the bass* and *Drums that follow the guitar* above. Drag the large dot on the pad, press the other section's dot, ⇧-drag to move both, double click for the middle. *Follows: ▾* goes from the bass to the guitar to nothing; *Another take*, the chips, *Fills* and *Feel* change the hits at once, on the right and in the lane. *Drum grid* shows the same item as any drum item.

### As built: the part

- **A part is a MIDI item that follows.** It holds ordinary notes, written by Moody, and beside them what they were made from: the source track, a point per section, Follow, the pieces, the fills, the feel and a take number. The engine, the Drum grid, render, MIDI export, copy and paste, arrangements and undo see a MIDI item and nothing more. A drum plug-in (EZdrummer 3 here) plays it through the track's drum map, so a hit is a kit piece's name, not a number.
- **It is made again** when what it is made from changes: a point dragged, a chip pressed, the source's items moved, recorded over, comped or trimmed, the item's transient sensitivity changed (once the new take is analysed, as *Fit take to its attacks* waits). Each change you make is one undo step (*Riff 1 busier*, *Follows Guitar Left*); a change of the source is not a step of its own, it rides on the source's edit. While playing, the hits change from the next bar.
- **The same settings give the same hits.** Nothing is left to chance at play time: the choices the source leaves open (a ghost here or there, an open hat) come from the take number. *Another take* (⌥R in the Editor) counts it up.
- **In the lane** it looks like any MIDI item, named *Follows Bass* (renamed by hand, it keeps your name). *Proposal:* a small link mark before its name, the content icon of a follow, so a part that is made is told from notes played.
- **Keep as notes** stops following: the hits stay, as the item's own notes. Nothing else is lost; ⌘Z makes it follow again.

### Making one

- **Editor › Drums that follow › New drums that follow** (`follow.new`; as built it asks nothing, so no “…”, and sits in the Editor menu's submenu with the other `follow.*` actions, since the Track menu is full; the palette finds it by *drums*, *groove*, *beat*, *generate*), and *Drums that follow this* in an item's and a track header's menu. The source is the selected track, or the track of the selected items.
- **Where it goes:** asked in the palette, *Put the drums on* (Beer, 2026-12-06): the first drum track that has nothing over that stretch first, then *A new drum track*, then the other drum tracks (one with something there gets the part as a new take), then the other MIDI tracks. Enter takes the first. The part plays the keys of the chosen track's drum map, found by its rows' names (*Kick*, *Snare*, *Hi-Hat Closed*, *Floor Tom*…; a piece the map has no row for stays on its General MIDI key); a track with no map gets General MIDI's in the same step. A new track goes under the source, with the first drum instrument installed and the General MIDI map. It spans the source's items there, from the bar the first starts in to the bar the last ends in, or the range when there is one.
- **Where it starts on the pad:** each section where the source is quiet (few, soft hits) starts low and to the left, each where it is loud and busy starts high and to the right, by the source's own hits per bar and their level. With no sections on the ruler there is one point for all of it.
- The Editor opens on it in the Follow view, and the status line says which track it follows.

### As built: the Follow view

A third view of the Editor for an item that follows, beside *Drum grid*. From left to right: the pad, the settings, the hits.

- **The line** says the item and *follow*, then *Follow \| Drum grid* (the Drum grid's segmented control, which gains *Follow* for such an item), *Follows: Bass ▾* (a menu of the project's audio and MIDI tracks, and *Nothing: its own groove*), *Another take*, *Keep as notes*. The view chosen is remembered per track, as the others.
- **The pad**, 260 wide and the panel's height, a square in the lane colour with a 4 × 4 grid: across, *Few hits* to *Many*; up, *Light* to *Hard*, 9.5-point faint words at its edges. A dot per section the part spans, in the section's colour and named beside it; the chosen one 7.5 across with a ring. A dashed line joins the dots in the song's order, so the shape of the song (a quiet verse, a loud chorus) is seen at once.
- **The settings**, a column 212 wide: the chosen section (its colour, name and bars), in words what its point makes (*eighth hats, a kick that answers; full snare*), then *Follow the bass*, a groove from 0 to 100% (70% at first), then *Plays*: chips for Kick, Snare, Hats, Toms, Cymbals; *Fills*: *Ends of sections*, *Every 4 bars*, *None*; *Feel*: *Straight*, *Swung* (found from the source when it swings).
- **The hits**: on top, the source's hits as strokes as tall as each is strong, in its track's colour; under them five rows, Cymbals, Hats, Toms, Snare, Kick, the hits made as the Drum grid's diamonds (taller the harder), outlined for the piece's other sound (open hat, ride, side stick). It shows the chosen section's first two bars and its last two, where the fill is, with a ⋯ between, so the groove and the way out of it are both in view. The playhead crosses it when it is in a bar shown.

| Input                             | Does                                                                                                         |
|-----------------------------------|--------------------------------------------------------------------------------------------------------------|
| Press on a section's dot          | Chooses that section; a drag moves its point. The settings and the hits show it.                             |
| Press on the pad, away from a dot | Puts the chosen section's point there; a drag goes on moving it.                                             |
| ⇧-drag on the pad                 | Moves every section's point together, keeping how they lie to each other: the whole song busier, or lighter. |
| Double click on the pad           | The chosen section's point back to the middle.                                                               |
| Drag the Follow groove            | How closely the kick and the accents keep to the source (⇧ finer); a double click, 70%.                      |
| Click a chip, a fill, a feel      | As they say; the hits change at once.                                                                        |
| Click a section on the ruler      | As now, and when the Follow view shows, it chooses that section on the pad too.                              |
| In the hits                       | Nothing in this proposal: hits are edited in the Drum grid. *Not acted out:* a click there to hear that bar. |
| ⌥R                                | Another take.                                                                                                |

### How the hits are made

- **What it listens to.** An audio source: its transients, as the item's transient sensitivity shows them, with their strengths (`moody-analysis` `onsets.rs`, kept per source; nothing is analysed again). A MIDI source: its notes' starts and velocities, chords as one hit. Muted items and takes that do not play are not heard.
- **On the project's grid.** Each hit lands on the nearest sixteenth of the tempo map and signatures where it is (a bar of 7/8 has fourteen steps; triplets when most of the source's off-step hits lie on them); a song played free has its grid from *Playing free*, so the drums follow the player's tempo. The source's off-steps also tell the feel: hits late by a steady share make it *Swung*, by that share.
- **The rule**, per bar, from the section's point (*x* few to many, *y* light to hard) and Follow:
  - **Kick** on the one and the three; on a source hit on a beat at once, on an off-step more readily the further right the point is, and the more Follow says. At 0% Follow it keeps a groove of its own and the source only sets the accents.
  - **Snare** on two and four, a side stick in the lowest third; ghost notes (velocity about 30) on the off-steps from a third of the way across.
  - **Hats** in quarters in the left fifth, eighths in the middle, sixteenths at the right; on the ride in the top quarter. An open hat on the last off-beat of a bar where the source hits there. Velocities from the beat (on the beat loudest) and the point's height, louder still where the source hits.
  - **Cymbals**: a crash on the first beat of each section.
  - **Fills** at a section's last bar (or every fourth): a beat at the left, two in the middle, three at the right, down the toms (the snare without them), in eighths or sixteenths with *x*.
  - A section's groove repeats every two bars except where the source changes, so it sounds played, not random.
- **Why a rule and not a model.** It is instant, the same every time, and can be read and tested; the pad's corners mean the same in every song. The mock runs it as written here.

**As built (2026-12-06) and what is left**

- **Built:** the part and its recipe, made again in the same undo step as any change to it or its source, after a new take is analysed too; a hand edit of its notes makes it plain notes and ⌘Z takes that back; `follow.new` from the item's and the track header's menus and the palette, with the points worked out from the source per section; the Follow view with the pad (dots, ⇧-drag, double click), *Follows: ▾*, *Another take*, *Keep as notes*, the Follow groove, the chips, the fills, the feel, and the hits with the playhead; *Follow \| Drum grid* per track.
- **Changed while building:** where the drums go is asked, and the part plays the drum map of the track chosen (Beer, 2026-12-06); the Drum grid's switch of such a part reads *Follow \| Piano roll \| Drum grid*; sections whose points fall together share one label (*Verse, Chorus*) and a press there takes the chosen one.
- **Not built yet:** the link mark before the name in the lane; the status line naming the source; ⌥R for another take (the button and the palette do it); a section clicked on the ruler choosing its dot; the feel found from the source (Swung is chosen by hand) and triplets; the drum instrument used last (a new track gets the first drums instrument installed); a map changed after the part was made (the kit is taken when it is made).

**Decided here**

- **An item, not a plug-in or a track kind.** A drum part that is notes on the drum track can be cut, copied into the arrangement, kept as notes, rendered and exported to REAPER like any other, and plays through whatever drum instrument is there.
- **A point per section**, because songs go up and down by section and Moody already has sections. Automation of the point over time would ask for a lane for a value nobody wants to draw.
- **A hit changed in the Drum grid makes the part plain notes** (Beer, 2026-12-06): the first change stops the following, as *Keep as notes* does; the status line says so and ⌘Z takes both back. Hits changed by hand are not kept on top of what is made: a hit you moved and a hit the rule then wants elsewhere would make two.
- **No drummers to choose, no styles in this first step.** The pad and Follow make the groove; the source makes it fit the song.

**Open**

- **When there is no drum instrument.** Moody has no drum sounds of its own: the new track gets the drum instrument used last, and with none, the part is made silent and the status line says to choose one. A small kit of Moody's own (the trackpad drums spike has synthesised ones) would make it work out of the box.
- **Kinds of groove** beside the one rule: *Half time*, *Four on the floor*, *Shuffle* as a menu in the line, each the same rule with other places for kick and snare.
- **Fills where the source rests:** a fill put where the guitar stops, rather than only at a section's end.
- **A bass source's low notes** could draw the kick and its high ones the snare; as proposed, pitch is not used.

**To build**, each step useful alone

- **The rule** in `moody-core` (`follow.rs`): the source's hits (from `transients.rs` or a MIDI item's notes) and the settings in, notes out; no window. Tests assert: at Follow 100% every source hit on a beat has a kick; at Follow 0% the kicks are the same whatever the source; hats per bar are 4, 8 and 16 at x 0.1, 0.4 and 0.9; no snare below velocity 60 except ghosts; the same settings give the same notes and another take differs only off the beats; a bar of 7/8 has no hit past its fourteenth step.
- **The part in the model:** a MIDI item's `follow` (source track, points by section id, Follow, pieces, fills, swing, take), saved with the project and kept by REAPER export as notes; made again after a source's edit and after its analysis arrives; `follow.new`, `follow.set_point`, `follow.set_source`, `follow.another_take`, `follow.keep_notes`. The rig asserts: `follow.new` on the bass gives one item on the EZdrummer track over the bass's span, one undo step; moving a bass item a bar moves its kicks with it; ⌘Z after *Keep as notes* follows again.
- **The Follow view** in the Editor, and the pad in the kit (`kit/pad.rs`, a row on its sheet: the dots, chosen, held, with its line). Places in the table of gestures (`gestures/editor.rs`): `FOLLOW_PAD` (Click, Drag, ⇧-Drag, Double), `FOLLOW_DOT` (Click, Drag), the groove as other grooves. The rig asserts: a drag of Riff 1's dot to the pad's right edge gives sixteenth hats in Riff 1 and leaves Riffage's hits; a look at the pad and the hits.
- In the mock: both states above.

**In the code**

- Used as built: `crates/moody-analysis/src/onsets.rs` (`Onset`, `threshold`), `crates/moody-core/src/transients.rs` (`of_item`, `sensitivity`), `crates/moody-analysis/src/beats.rs` and `crates/moody-core/src/free.rs` for a grid played free, `Content::Midi` in `crates/moody-model/src/project.rs`, drum maps in `crates/moody-ui/src/drummap.rs` and `editor/maps.rs`.
- Built: the rule, the actions and remaking in `crates/moody-core/src/follow.rs` (`make`, `bars`, `heard_hits`, `fit`, called from `Session::transact`); the recipe `Follow` in `crates/moody-model/src/follow.rs`, on `Item::follow`; the view in `crates/moody-ui/src/editor/follow.rs` (`FollowLayout`); the pad in `kit/pad.rs` (`REACH` 12, `DOT_R` 5); places `FOLLOW_*` in `gestures/editor.rs`. Tests: `moody-core/tests/it/follow.rs`, `moody-ui/tests/it/follow.rs`. The mock: `mock/19-follow.js`.
