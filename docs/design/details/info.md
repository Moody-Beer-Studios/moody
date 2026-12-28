# Properties and missing files

Builder details for the design page's `#info` (What an item is made of, and where its file went). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

20 · Info and missing files

## What an item is made of, and where its file went

A Properties window tells about the selected item and the file it plays. A file that is missing is looked for, near the project first.

Media files and relinking by folder: as built finding missing files, near the project, in a folder and everywhere: as built Properties, the Item and File blocks read only: as built Find this file… and Find… for one missing file: as built the File block under Media files and the Finder button: as built editing in it: proposal

Try *Properties of an item* and *Media files* above; in Media files, press *Find missing files*.

### As built

- **Media files lists every file the project uses** with its length and where it is: in the project, outside it, or offline and why ([Render, Click, Media](panels.md)).
- ***Relink…* asks for a folder or a file** and looks through the folder for the missing ones; a folder or file dropped on the list does the same. A click on a missing line first makes a chosen file stand for that line.
- **A file is taken for a missing one** when it has the same name, rate, channels and length, or the same content under any name. One of the same name and length whose bytes differ is taken too, and said. What is found is relinked at once, as one undo step, and each line says how it was found.
- **A search stops** after 200 000 files and goes 12 folders deep. It runs beside the window, says how far it is, and can be cancelled.
- **Properties** (⌘I, *Properties…* in an item's and a take's menu) tells about the selected item: its name, track, start, end and length in bars and in time, the name of its file and the part of it that plays, as two times and as a bar, its gain and fades, its take lane, and what was done to it. A MIDI item says its notes and channels; several items say how many, from where to where, their length together and their files. It follows the selection, and nothing in it can be changed yet.
- **Under an audio item's block stands its file's:** the name; where it is (in the project, outside it, or offline and why); its folder, shortened from the front, or where it was when it is offline; its kind, rate and channels, and the rate it is converted to when the device runs at another; its length; its size while it can be read; and *Used by*, a link that selects the items playing the file and puts the playhead on the first. The palette's *Select the items that play a file* does the same for a file chosen by name.
- **An offline file's block ends with *Find…***, *near the project first*: it looks for that file alone and opens Media files on what it found.
- The folder ends in a button that shows the file in the Finder (`media.reveal`, also a line of the palette and the File menu, by a file's name; as built 2026-11-28). A click on a line of Media files shows the same File block at the foot of the list, past a line, and a second click hides it; the list keeps at least half the room (as built 2026-11-28; the size is said in Properties only). Not there yet: the bits and the dates. Inside the main window a press on the Properties window stays the window's.

### As built: finding files that are missing

- **A find changes nothing; it offers.** Each file that fits a missing one becomes a line under it in Media files: where it is (the home folder as `~`), how it fits (*same file*, *renamed, same content*, *same name and length, other bytes*) and its own *Relink*. Of the same content, files found by name come before renamed ones; a file of the same name and length with other bytes is offered only when none of the same content is found.
- **On opening a project with offline files, Moody looks near it by itself,** for at most 4 seconds, beside the window: through the project's folder (12 deep), the folders the project's other files are in (not below them), and where each missing file would be had a folder above the project moved with it (a tail of its old path, under each folder above the project). Media files does not open. What it finds is said once in the message, and the status line says *Found 2 of 3: Relink* beside *3 offline*: a click there relinks them, in one undo step. Until then the project is as it was opened. When it finds nothing, nothing is said beyond *2 offline*.
- ***Find missing files*** is a button in Media files while any are missing, lit until a find has offered something, and a line in the palette and the File menu (`media.find`, with `where`: empty for near the project, `everywhere`, or a folder). It looks near the project, and opens the window when it was closed.
- **After a find, its line says what it found** (*Found 2 of 3 near the project*) and offers, from the right: *Relink all* while it offered anything, *A folder…* (the system's chooser, then the same find in that folder, `media.choose_find`) and *Everywhere*, while files are still offline.
- ***Everywhere*** asks Spotlight (`mdfind -name`) for files of the missing names and checks each as above, so a renamed file is not found that way. Where there is no Spotlight it walks the home folder, within the limits of a search.
- ***Relink all*** takes, for each missing file, the first file found when all its files have its content (or there is only one). A missing file for which two files that differ were found waits: the message says so, and one is chosen with its own *Relink*. The palette's *Relink the missing files found* (`media.relink_found`) does the same, or, given a source and a file, takes that one.
- **After relinking to files outside the project** the message ends with *2 outside the project: Collect into project copies them in*; so does a relink from *Relink…*.
- ***Relink…*, a dropped folder and a file chosen for a line still relink at once:** the place is the person's own choice. Only what Moody looks through by itself is offered first.

### Proposed: an item's properties, in a window

- ***Properties…* in an item's menu opens the Properties window** on that item; ⌘I does the same for the selected one, and closes the window again. A take in its lane and a piece of a comp have the same line.
- **It is a small window of its own** ([Panels](lower.md)), 300 points wide. It can stand beside the main window or on another screen, and stays open while you work.
- **There is one, and it follows the selection.** Select another item and it tells about that one, so a row of items is gone through with the window open. With nothing selected it says so.
- **Several items:** how many, from where to where, their length together, and how many files they play, saying so if one is offline.
- **The inspector stays the track's.** I opens it as today, and it does not change with the item selected.

| Block      | Says                                                                                                                                                                                                                                                                                                  |
|------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Item       | Name. Start, end and length, in bars and in time. The part of the file it plays, as two times and as a bar that shows where in the file that lies. Gain. Fades. Stretch and warp markers, when it has any. Its take lane, when it is a take. What was done to it: muted, reversed, rendered.          |
| Item, MIDI | Name, start, end and length. How many notes, from the lowest to the highest. Its channels. No file.                                                                                                                                                                                                   |
| File       | Name. In the project, outside it, or offline and why. Its folder, with a button that shows it in the Finder. Format: kind, bits, rate, channels; and that it is converted while playing when its rate is not the project's. Length. Size. When it was recorded here or imported. Which items play it. |

- **A value that can be changed is changed here too:** a double click on the name, a time, the gain or a fade turns it into a field, as in the top bar's position.
- ***Used by* is a link.** A click selects the items that play the file and puts the playhead on the first.
- **The File block is also the foot of Media files:** a click on a line there shows it. So a file is told about from either end: from an item that plays it, and from the list of files.
- **An offline file** says where it was and what the project still remembers of it: its length, rate and channels. Its block ends with *Find…*.

### As built: finding one file

- ***Find this file…*** is in an item's and a take's menu only while the item's file is offline (between *Rename* and *Properties…*), and in the palette (`media.find_file`, with a source, or the selected item's). *Find…* at the end of an offline file's block in Properties does the same. It looks near the project for that file alone, opens Media files and offers what it finds under its line; nothing is relinked. *A folder…* and *Everywhere* after it look for every missing file.
- **A file that is not found stays offline** and keeps its line; the message says *Looking near the project: snare.wav is not there: A folder… or Everywhere looks further*. Its items stay hatched and silent, and the project opens, plays and renders around them as today.

**Decided here**

- **A window, not a part of the inspector.** Version 40 of this page put the item above its track in the inspector. A window is opened where the item is, by its menu, and does not take the left zone or push the track's routing down.
- **One window that follows the selection,** not a window for each item. Comparing two items side by side is given up for never having to close a stack of them.
- **One File block, shown in two places,** so that an item leads to its file and a file to its items.
- **Finding is a step before relinking,** with the results in sight: with a search that looks wider, a wrong file of the same name and length is more likely. A project does not change by being opened. *Relink…* on a place chosen by hand still relinks at once.
- **Of two files that differ, Moody does not choose.** *Relink all* takes a file only where all that were found have the missing one's content.

**Open**

- **Levels in the File block:** the file's peak, and its loudness. Neither is kept today; the peak could come with the waveform's peaks, the loudness costs a pass over the file.
- **The bits and the dates** are not in the project: an offline file cannot say them. Either they are kept from now on, or the block leaves them out for a missing file, as the mock does for size and date.
- **A file nothing uses:** whether Media files offers to remove it from the project, and to delete it from `audio/`.
- **Replacing a file that is not missing** by another of the same length, from its File block.
- **Whether the first search on opening should be a setting,** for projects on slow or networked disks. Today it stops after 4 seconds.
- **Formats other than WAV.** A search looks only at `.wav` files, as relinking always has.

**In the code** (`crates/moody-ui/src/`)

- `relink.rs`: the rules for taking a file (`How`: `Same`, `Length`, `Renamed`, `Chosen`), `MAX_FILES` 200 000, `MAX_DEPTH` 12, `search` and `collect` as tasks on a thread. `look` and `Scope` (`Near`, `Folder`, `Everywhere`): a find, which ends in `Outcome::Offered` with every file that fits; `candidates` are the rules both share; `moved_with` the tails of an old path under the folders above the project. `mediapanel.rs`: the list and the lines found under it (`OfferLine`), `media.find`, `media.choose_find`, `media.relink_found`, `media.relink`, `LOOK_ON_OPEN` 4 s, the notice in the status line; `app/status.rs`: the piece *Found 2 of 3: Relink* (`STATUS_FOUND`).
- `moody-model/src/project.rs`: a `Source` keeps `path`, `hash`, `rate`, `channels` and `frames`. Not the bits, not a date.
- The files only fx play from (responses, captures, samples, slices) are lines too, by `relink::fx_source`: found by name (`How::Name`, or `Picked` by hand), collected into `files/`; `mediapanel.rs` gathers them when the document changes (`gather_fx_files`) and moves every use of a file at once (`move_media`). Their File block says *Used by* as *Amp on Guitar*.
- SPEC S-7 (missing media in one list, relink by folder) and S-8 (collect) are built.
- `properties.rs`: the window and its lines; `item.properties` is on ⌘I in `keymap.rs`. It is a window of the system's where egui can open a second one, else a window inside the main one, as in the rig; there a press on it is the window's (`Part::Properties` in `pointer.rs`), and what lies under it does not react. `media.select_items` is in `properties.rs` too; the two places of the window are lines of `gestures/overlays.rs`.

**To build**, each step useful alone

- **Built** (`window::properties`), but for the window of its own, which no test reaches and nobody has looked at yet. The Properties window with the Item block, read only: `item.properties`, *Properties…* in the item's menu, ⌘I. It is a viewport of its own, as the Arrangement will be. The rig asserts with `texts_in` on the window: after ⌘I on a selected item it holds the item's name, its start and the name of its file; after selecting another item it holds that one's; a second ⌘I closes it.
- **Built in Properties** (`window::properties::the_file_block…`): the File block and *Used by* as `media.select_items`, which the palette and the File menu run on a file by name. The rig asserts: the items selected are those of that source, and the playhead is on the first. The button at the end of the folder (`PROPS_REVEAL`, `window::properties::the_folders_button…`): the rig asserts the file it shows, from the button and from the palette by name. The block at the foot of Media files (`MEDIA_USED`, `MEDIA_FIND_ONE`, `MEDIA_REVEAL`; `media::a_click_on_a_line_shows_the_files_block…`): the rig asserts what it says, that the list gives it room, and that Used by and the folder's button lead where Properties' do. **Still to build:** the bits and the dates (see Open).
- **Built** (`media::`): finding apart from relinking, `media.find` and `media.relink_found`; the search near the project on opening and its piece in the status line; *A folder…* and *Everywhere*. The rig asserts: a find leaves no undo step; two files that fit one source are both listed, and *Relink all* leaves that one to be chosen; a renamed file in the project's folder is offered on opening, and the status line's click relinks it as one undo step; a file is found where the folders above the project moved with it. *Everywhere* is not reached by a test: the rig would walk the home folder.
- **Built** (`media::an_offline_item_s_menu…`): *Find this file…* and *Find…* in the File block (`PROPS_FIND`). The rig asserts: the menu has the line on an offline item and not on one whose file is there; it offers the one file and not another found beside it; *Find…* in Properties offers the other.
- The mock's states: *Properties of an item* and *Media files* above. In the mock the file's format, size and date are made up, values cannot be typed, there is one missing file, and the search always finds it, renamed, after a second.
