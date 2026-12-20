# Project templates

Builder details for the design page's `#templates` (Start a song from a set-up you made once, with only the tracks it needs). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

20b · Templates

## Start a song from a set-up you made once, with only the tracks it needs

A template is a project kept to start others from: the band's tracks with their fx, inputs and sends, the click, a tempo and sections. A new project starts from one, and you tick off the tracks this song does not need before it opens. The same list brings a few tracks from a template, or from any project, into the song that is open.

as built 2026-12-08, but what “As built” below leaves out

Try *New project from a template*, *Import tracks from a template* and *Save as template* above. In the template list, Enter goes on to its tracks; in the tracks, Space or a click ticks and unticks, ⌘A ticks all or none, typing narrows, Enter starts. In the mock the new project is not drawn: the status line says what it would hold.

**As built** (2026-12-08), and where it differs from what follows

- **Built:** *Save as template…* (name, then *What “Band” keeps* with the set-up fixed, the song ticked when there is one, items unticked; a taken name, case aside, asks *Replace*, Esc keeps it), *Open a template…*, *Remove a template…*, *Show the templates in the Finder*, in File › Templates. ⌘N asking *Start from* once a template exists, then *Start with*: the song row, a line, the tracks ticked. *Import tracks…* in Track › Tracks from… (the Track menu was full): *Tracks from* lists the templates and the recent projects; then *Its song* and the tracks unticked and *With their items* apart, ticked for a project, unticked for a template. One undo step, the tracks selected, below the last selected track (in its folder when it is in one); sends found by name or left out and said; recordings copied (hard-linked where the disk allows) into this song's folder.
- **The tick list** in the palette (`Mode::Tick`, `ticks.rs`): Space or a click ticks, a folder ticks what is inside and shows a dash when some are, ⌘A ticks all tracks or none, typing narrows (a folder stays above a match), ⏎ goes on, with nothing ticked it says *Tick something first*. A track's kind beside it is *folder*, *click*, *MIDI*, *audio · in 1*, *bus* (a track others send to) or *audio*. A click on a row is a line of its own in the table of gestures, `PALETTE_TICK`.
- **Not built yet:** the `templates_dir` setting (the folder is always `~/Music/Moody/Templates`); File's submenu with each template by name; *Another project…* and dropping a project on the lanes; *Import tracks…* in the empty lane's menu; the title *Band — template*; new ideas named after their template; a folder's output to the master when the folder is left out (outputs are not touched); Remove moves to the Trash on the Mac only (elsewhere it says to remove the folder by hand).
- **Differs:** an imported song keeps the items where they lie in seconds, not in bars. A template saved from an idea whose recordings lie outside its folder points at them where they are, as Save a copy does.

### What a template is

- **A project, kept among the templates.** A folder in `~/Music/Moody/Templates/`, beside `Ideas`, named after the template: *Band*, *Vocal demo*, *Drums only*. It holds what a project holds, in three parts that are chosen apart, when saving and when starting (Beer, 2026-12-08):
  - **The set-up:** the tracks (fx with their settings, instruments, inputs, outputs, sends, folders, edit groups, colours, names, heights), the master, layouts, visibility sets, render presets, the sample rate. Always there: it is what a template is for.
  - **The song:** tempo, signature and key, sections and markers, the click's regions and bars, arrangements. A band's set-up is the same for every song; the tempo and the form are not, so a template can leave them out, and a new song from it starts at 120 bpm, 4/4, with no sections, as an empty idea does (or is played free, [\#free](free.md)).
  - **Items**, with their recordings.

  Not its undo history.
- **Changed by opening it.** *Open a template…* (`project.open_template`, File menu and palette) opens it as any project; the title says *Band — template*, and ⌘S writes the template. A song opened from it is never the template: it is a new idea.
- **Folders, so they travel.** A template made on one Mac can be copied into another's Templates folder, or shared with the band in a synced folder: *Templates* in *Settings › Files* sets where Moody looks (`templates_dir`), and the list is read again when the folder changes, as track presets are.
- **Not a track preset.** A track preset ([\#groups](groups.md)) is one track's set-up, for any song, and is put on a track. A template is the start of a song: several tracks and how they are wired, and the song's own lines. Each stays as it is.

### Saving one

- ***Save as template…*** (`project.save_template` {`name`, `song`: yes or no, `items`: yes or no}, File menu and palette) asks in the palette, as Moody asks: the name first, the project's own suggested (an idea's empty), then *What the template keeps*, three rows that tick as the tracks do: *Tracks, fx and routing* (ticked and fixed: *always kept*), *The song: 132 bpm · 7/8 · 4 sections* (ticked), *Items: 23, with their recordings* (unticked: set-up first, as Beer chose). Enter saves. Without the song, the template has none of the song's lines: no tempo changes, no sections, no click regions, no arrangements. With items, their recordings are copied (hard-linked where the disk allows) into the template's folder: a guide track, a count-in, a drum loop to jam over.
- **A name that is taken** asks once more: *Replace the template “Band”?*, with *Replace* and *Back*. The project that is open stays the one open, unchanged and in its own folder; the status line says *Saved as the template “Band”: 9 tracks, the song, no items*.
- *Remove a template…* (`project.remove_template`) asks which and moves its folder to the Trash; *Show the templates in the Finder* (`project.reveal_templates`) opens the folder.

### Starting a song from one

- **⌘N asks only once there are templates.** With none, New project is what it is now: a new idea (one armed track, *Audio 1*), at once. With some, the palette asks *Start from*, with *Empty* as the first row (so ⌘N ⏎ is still a new idea), then the templates, the last used first, each with what it holds beside it: *9 tracks · 120 bpm · 4 sections*, or *9 tracks · no song*, *with items* where it has them. `project.new` takes `template`: given, nothing is asked.
- **Then the song and the tracks, all ticked.** The palette's second question, *Start with*, has the song first, as a row of its own: *The song: 120 bpm · 4/4 · Intro, Verse, Chorus, Outro*, ticked (left out when the template has none). Unticked, the new song keeps the template's set-up and starts as an empty idea's song would. A line, then the template's tracks in their order, a folder's indented under it, each with a tick, its colour and its kind (*audio · in 1*, *EZdrummer 3*, *bus*). All are ticked. Space or a click on a row ticks or unticks it; a folder's tick takes the tracks inside along, and a folder with some ticked shows a dash. ⌘A ticks all, or none when all are. Typing narrows the rows (a folder stays above a track that matches), and Space still ticks while narrowed. The first line counts: *Start with · the song, 7 of 9 tracks*. ⌘A is for the tracks; the song's row is ticked alone. ⏎ starts, Esc goes back to the templates.
- **The new project** is an idea, as ⌘N makes now, with the template's song when it was ticked and only the ticked tracks; nothing of it is an undo step. The status line says *A new idea from “Band”: 7 of 9 tracks, its song*. An idea named after its template (*Band 2026-12-08 21.06*) is easier to find among the ideas.
- **What a track left out takes with it:** sends to it go (a send is to a track, not a name, inside one project); a track whose output was a folder left out goes to the master; a folder left out with some of its tracks ticked keeps them at the top level, in its place; a visibility set or a layout's sets forget it; an arrangement is not touched (it holds sections). Automation goes with its track.
- **A start without a project** (`start_with` in *Settings › Files*) gains *a new song from a template*, with the template to use: Moody then opens with that template's every track, asking nothing, so P1 holds (launch, R, recording). ⌘N still asks. Built as `start_with = "template"` and `start_template`, the template's name, chosen in *Settings › Files* from the templates there are; left empty (*Ask which*) the start asks as ⌘N does; a template that has gone gives a new idea and says so.
- **In the menus:** File has *New project* ⌘N, then a submenu *New from template* with each template by name (and *Open a template…*, *Save as template…*, *Remove a template…* under a line); choosing one goes straight to its tracks.

### Bringing tracks into the song that is open

- ***Import tracks…*** (`track.import` {`from`, `tracks`, `items`, `song`}, Track menu, the empty lane's menu and the palette) asks *Tracks from*: the templates, then the recent projects (by name, where each is beside it), then *Another project…*, the system's chooser. A REAPER project is not offered here: it has its own import.
- **The same list of tracks, none ticked** this time, since a few are wanted: *Tracks to import · 2 of 9*. When a ticked track has items, a last row, apart, says *With their items*, ticked for a project and unticked for a template saved set-up only (it has none). The song is a row too, at the top and unticked: *Its song, in place of this one's*. Ticked, its tempo, signature, key, sections, click and arrangements replace this song's (the items stay where they lie in bars); it can be ticked with no track, to take only a song's form or tempo map. Enter adds them, as one undo step.
- **Where they land:** after the last selected track, inside its folder if it is in one; with none selected, at the end. They come selected, as a pasted item does, so a ⌘G or a move follows. One undo step, *Import 2 tracks from “Band”*.
- **What they bring:** their set-up as the template has it, plug-in states too; their automation; their items, if asked, the recordings copied into this project's folder (Collect's rule: nothing points outside). Their folder, when it was ticked. Not the song, unless its row was ticked: tempo, sections, key and the click stay this song's.
- **Sends and outputs, by name.** A send to a track imported with it goes to it. A send to a track not imported goes to the track of that name here (the first, as a track preset's send does), else it is left out. An output to a folder not imported goes to the master. A name that is taken here is kept: two tracks may share a name, and the colour tells them apart. The status line says what was left out: *2 tracks from “Band”; the send to “Room” was left out: no track of that name*.
- **Dropping a project** on the lanes (a `.moody` document, or its folder) offers the same list, from that project.

| In the list of tracks   | Does                                                                               |
|-------------------------|------------------------------------------------------------------------------------|
| ↑ ↓, the pointer        | Moves the lit row.                                                                 |
| Space, a click on a row | Ticks or unticks it; on a folder, it and every track inside.                       |
| ⌘A                      | Ticks every row, or none when all were ticked.                                     |
| Typing                  | Narrows the rows by name and kind; a match's folder stays.                         |
| ⏎                       | Starts the project, or imports, with the ticked tracks; with none ticked, says so. |
| Esc                     | Back to the templates; again, closes.                                              |

**Decided here**

- **The palette asks, there is no dialog** ([\#palette](palette.md): Moody asks with the palette). Ticking is new to it: a *choice of several*, which the palette lacks today, with Space to tick since Enter answers. Other questions can use it later (which stems to render, which tracks to freeze).
- **A template is a project folder**, not a file of its own kind in the config folder: it can hold recordings, opens and saves like any song, and can be shared by copying a folder. Track presets stay in the config folder, as they are the user's, not a song's.
- **⌘N asks only once there is a template**, and *Empty* is first: launching straight into recording (P1) never waits on a question.
- **All ticked to start, none ticked to import:** starting, most of a template is wanted; importing into a song, a few.
- **Sends by name when importing**, the track presets' rule, so a vocal from a template finds this song's *Reverb* bus.
- **Items are asked for when saving**, *Set-up only* first (Beer, 2026-12-08): most templates are a set-up, but a guide track, a count-in or a loop is sometimes the point.
- **The song is apart from the set-up** (Beer, 2026-12-08: tempo and sections are a different thing from tracks, fx and routing). It is one row, not one per line: tempo without its sections, or sections without the tempo they were laid in bars against, would not fit together.

**Open**

- **Templates Moody brings**: one or two to start with (*Band*: click, drums, bass, two guitars, vocal, a reverb bus) would show the feature on a first start, but need instruments every Mac has.
- **A template per kind of start**, such as the start without a project choosing its template by the device plugged in, waits until someone asks.

**To build**, each step useful alone (steps 1 to 5 built 2026-12-08 but for what “As built” above leaves out)

- **1. Templates, saved and opened** (`projects.rs`: `templates_dir` beside `ideas_dir`, `project.save_template` as `save_copy` into it with the items left out when asked, `project.open_template`, `project.remove_template`, `project.reveal_templates`; `settings.rs`: `templates_dir`). The rig asserts: saving set-up only gives a folder whose project has the tracks, sends, tempo and sections and no items or sources; with items, the recordings are there; a taken name asks; the open project is unchanged.
- **2. Several of a choice in the palette** (`palette.rs`: a question whose rows tick, `ask_ticks`, rows with a depth and a tick of three states, Space, ⌘A, narrowing that keeps a folder). The rig asserts the table above, on a made-up list, with `texts_in` for the count in the first line.
- **3. A new project from a template** (`project.new` with `template`, `tracks` and `song`; a core function that keeps the named tracks of a project and fixes sends, outputs, folders and sets). The tests assert, in `moody-core`: leaving out a bus drops the sends to it; leaving out a folder lifts its ticked tracks to the top in its place and sends their output to the master; automation goes with its track. In the rig: ⌘N with no templates is a new idea at once; with one, *Empty* is first, a template goes on to its tracks all ticked, and Enter opens an idea with the ticked ones; `start_with` = template opens with every track.
- **4. Importing tracks** (`track.import`; recordings copied as Collect does). The tests assert: the tracks land after the selected one, inside its folder, selected, as one undo step; a send finds a track of its name here or is left out and said; with items, the sources are in this folder; a dropped project offers its tracks.
- **5. The menus**: File's *New from template* submenu, read from the templates as the layouts' list is; Track's *Import tracks…*. A click on a row to tick is a new line of the table of gestures (`PALETTE_TICK`), so `tools/gestures.sh` was run.
- The mock's states: *New project from a template*, *Import tracks from a template*, *Save as template*.

**In the code:** `crates/moody-core/src/templates.rs` (`has_song`, `drop_song`, `drop_items`, `keep_tracks`, `import`), `crates/moody-ui/src/templates.rs` (the commands), `crates/moody-ui/src/ticks.rs` (the tick list), `crates/moody-ui/src/projects.rs` (`new_project`, `save_copy`, `place_to_start`, `start_from_template`), `crates/moody-ui/src/settingswindow.rs` (`start_template` as a list to pick from), `crates/moody-ui/src/app/mod.rs` (`ideas_dir`), `crates/moody-ui/src/palette.rs` (`ask_choice`), `crates/moody-core/src/presets.rs` (sends by name, `put`), `crates/moody-ui/src/presets.rs` (a folder read again when it changes).
