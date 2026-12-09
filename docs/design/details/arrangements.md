# Arrangements

Builder details for the design page's `#arrangements` (Play the sections in another order without moving them). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

17 · Arrangements

## Play the sections in another order without moving them

An arrangement is a list of sections with a count each. The timeline stays as it lies.

as built, the window and the top bar's chip too editing one that is not playing, stepping by hand: as built; recording while one plays: off

Try *Arrangement* above and press Space. It is a window of its own ([Panels](lower.md); as built 2026-11-27, before it was a panel of the lower zone with its two lists side by side), opened from the Song menu, the palette or ⌘4, with its parts stacked in a column: a tab for *Timeline* and one for each arrangement, what plays, the project's sections to pick from, and *New*, *Duplicate*, *Rename*, *Delete* and *Apply* at the foot.

- **An entry** is a band in its section's colour: its number, the section's name, how long it lasts with its repeats, **−** and **+** around the count (1 to 99), and a cross to take it out. The entry that is playing is lit.
- **Adding:** double-click a section, or drag it into the list; a line shows where it lands. **Reordering:** drag an entry. A click on an entry, while stopped, puts the playhead on its section.
- **The list's head** adds it up: *Plays · 4 sections · 1:46*.
- **Playing:** play starts from the playhead if it is inside one of the arrangement's stretches, otherwise from the first. The engine jumps between stretches with short fades and stops after the last. With the loop on, or while recording, the timeline plays as it lies.
- **In the Sections lane** every section says its places in the arrangement, and the ones left out go pale ([Ruler](ruler.md)).
- **Elsewhere:** each arrangement is a line in the palette (*Play arrangement “Live”*) and a column in Render. A section's menu has *Add section to arrangement*. *Apply* rewrites the timeline to lie as the arrangement plays.
- A new arrangement's name, and *Rename*, are asked for in the palette. Sections, lanes and tracks are renamed in place.

**Decided here**

- **A chip in the top bar's centre**, after the click: the arrangement's name, and *· 2 of 5* while it plays. It only appears when an arrangement is chosen, and a click opens the window. It is the Arrangement's only trace in the main window. It replaces the words the app's top bar appends.
- Choosing an arrangement in the mock turns the loop off, so that it plays. In the app the loop simply wins; a hint in the panel's line may be kinder than either.

**Editing one that is not playing, stepping by hand, recording while one plays** (proposed and built 2026-11-28)

- **A tab shows; a mark plays.** as built (2026-11-28): each tab has a ▶ before it, an icon button, in the accent on what plays; the list's head says *Plays* or *Not playing*; the foot's buttons work on the tab shown. `arrangement.show` (view state, `view.arrangement_shown`, which follows what plays until another tab is chosen). Test `arrangement_panel::an_arrangement_shown_is_changed_while_another_plays_on_unchanged`. As proposed: before, choosing a tab also made that arrangement the one that plays, so another could not be looked at or changed without hearing it. The tabs become what the window shows; the one that plays has a ▶ before its name, and a click on the ▶ of another tab (or *Play an arrangement*) moves it there. *Timeline* has its ▶ too. Adding, moving, counting and removing entries work on the tab shown, whatever plays. The top bar's chip names what plays.
- **Stepping by hand:** as built *Next entry* and *Previous entry* (`arrangement.next_entry`, `arrangement.previous_entry`; Song menu and palette, no key by default). While it plays, the step happens at the next bar line, with the same short fade as the engine's own jumps, so it lands in time; the entry waiting is outlined in the list. Stopped, it moves the playhead to that entry's section. A click on an entry while playing queues it the same way, where today it does nothing while playing. An entry repeated counts its repeats: *Next* from the first of three plays the second.
- **Recording while one plays: off** (Beer, 2026-11-28, in place of what was proposed here). While an arrangement is chosen to play, R and the record button record nothing and the status line says *cannot record while “Live” plays: choose Timeline to record*; no armed track is made for it. Choosing *Timeline* records again. as built (`App::toggle_record`; test `window::arrangements::recording_is_off_while_an_arrangement_is_chosen_and_says_so`).

**Built**

- The view keeps what the window shows apart from what plays: `view.arrangement_shown` (`Some(None)` the timeline, `None` following what plays) and `view.arrangement`. `arrangement.show`; the entry actions' empty `arrangement` is the one shown.
- A step by hand changes the route the engine is given (`App::queue_entry` in `arrangements.rs`): the stretch being played is cut at the next bar line, and the entries from the one stepped to follow; `Engine::set_leg(0)` says which stretch holds the transport. The jump at the cut is the engine's own, with its short fade. The route goes back to the arrangement's when playback stops.
- Tests: `arrangement_panel::an_arrangement_shown_is_changed_while_another_plays_on_unchanged`, `window::arrangements::next_and_previous_entry_step_at_the_bar_line_while_playing_and_move_the_playhead_when_stopped`, `arrangement_panel::a_click_on_an_entry_while_playing_queues_it_outlined_from_the_next_bar_line`.
