# What is built of the design

The implementation state of every feature on the design page ("Moody Window Layout",
https://claude.ai/artifact/J34MeavF4a18xnHGDh5W5x). The page holds the designs only; this file says what of
each is built. A pull request that builds part of a feature updates its row here, in the same pull request.
Builder details (sizes, the code, gestures, tests) are in `details/<id>.md`.

| Feature | Page | State | PRs | Still to build |
|---|---|---|---|---|
| [About window](details/about.md) | `#about` | Built |  |  |
| [The track header](details/strips.md) | `#strips` | Part | 65, 79 (design) | Design: now Track Headers Compared `#try` (settled 2026-12-14), in place of Moody Track Strips. Built, stage 1: the kit's header icons, buttons, level block and knob; the header in three lines that wrap, with *+n*; the width traded for the pan and the level's width; the headers' width dragged (196 to 520) and kept; heights landing on 24, 48 and 68; the level block as the volume, with its value, peak hold and a clip mark that stays. Built, stage 2 (2026-12-15): the chain's dot beside fx and the same switch in the fx list, which dims while the chain is off or frozen; the monitor button of an armed track; the freeze button kept on a track armed only by being selected; the io list (input chosen in place, what it gets, sends with their switch, level and cross, *Add a send*, the output with the polarity and the track's level) in place of the stopgap; routes outlined from the io button and the list's names. Built, stage 3 (2026-12-15): the automation's icon for its own track (A for all); automation rows with their header (bypass dot, name on as many lines as fit with the list of parameters, W as the track's mode, the cross that hides a row, the value's bar and text), 48 high and dragged from 24; the row *+ Add automation* with *Show all · n hidden*; frozen chain rows; take rows a level in with a swatch, 0.6 of the track and dragged from 18; the rows' heights kept. Built, stage 4 (2026-12-15): freeze on folders, in the engine, the session and the header: a folder freezes with every track inside it into one file of its own and one for each track that sends out of it, nothing inside is computed, the folder's fader, pan and sends and the level and mute of a send that leaves it stay live, edits inside are refused naming the folder; the pale snowflake, the frozen rows, fx list and io list of a track inside. Built, the refinement of 2026-12-15 (`docs/design/track-controls`, the Proposal), stage 1, the look: its colours in the two themes (the whole window's); M S R 19 × 18, lined, lit in one fill each on both themes; a selected header cool blue with its lane washed, a folder's header a step lighter; icons stroked 1.55, the fx with its dot, the io and the automation with its mode each on a faint ground, lifted as one; a row with line 1 alone has it in its middle; the pan's ring faint and its pointer heavier; the level block on its own dark ground. Stage 2, the level block's inside: a rail a channel of the track's format (one of 6, or two of 4, upright in the thin meter) with its own level and peak hold, the fader a white bar that is amber while pointed at or held, a band in the io list's blocks. Stage 3: freeze out of line 2 and into the header's right-click menu (*Freeze track*, *Unfreeze track*, *Frozen with …* and *Disarm to freeze* that cannot be chosen), a snowflake before the name of a track or folder that is itself frozen, which unfreezes and fills while a freeze is under way; the format and the polarity in the io list's heading (*name · I/O*), at half strength on a frozen track. Stage 4, items, lanes and the names: an item's body with a line inside it and its name bold in a strip across the top in a row of 40 or more; the waveform's ink, the grid's lines and a frozen item's stripes as the Proposal's; a muted item grey; a folder's row a band a block, shown whole while what is under it is selected; the header's names in the bold. Nothing of the Proposal is left to build. After Beer tried it (2026-12-16): a lit letter's fill stays inside its line; the input of an armed track is lined under the pointer and its arrow touches the jack; the width's grip is as high as the timeline; a tooltip stays through a press. No input (2026-12-16): a track or folder can be given no input (`track.set_no_input`, the first line of every choice of inputs): no R, no input and no monitor in its header, never armed, nothing recorded on it; its io list's *In* line gives it one again. The master and the monitor, pinned (2026-12-16): two rows under the headers, over the foot, that the tracks scroll beneath: the master with its level block (gain and meter) and its fx list, the monitor with its level, Mute, Dim, Mono and Swap; not tracks (not selected, hidden, counted or dropped on). To build: the master's automation rows under its pinned row and the monitor's fx from its row; the takes of a folder (the core has no take across tracks, see the details), a send into a frozen folder from outside (it refuses the freeze today), a dim state for the inert lines of an inside track's io list, a row with points moved to another parameter; the mixer panel stays until then. |
| [Layouts](details/model.md) | `#model` | Built | 34 | The three sets of headers were retired on 2026-12-15 (one header for every track): the setting, `view.header_preset`, *Headers show…* and a layout's `headers` are gone, and old files load without a problem line. Putting back the built-in layouts the app had. |
| [Left zone: inspector and track list](details/hiding.md) | `#hiding` | Built |  |  |
| [Mixer and Path](details/mixer.md) | `#mixer` | Built |  |  |
| [Panels, docks and windows](details/lower.md) | `#lower` | Built | 111 |  |
| [Settings, drops and notices](details/rest.md) | `#rest` | Built |  |  |
| [Status line](details/status.md) | `#status` | Built |  |  |
| [Top bar](details/top.md) | `#top` | Built | 71, this PR: loop without a range loops the whole song |  |
| [Track headers](details/headers.md) | `#headers` | Built, then replaced | 34 | Replaced on 2026-12-15 by the header of `#strips` (see its row): the Mix header's volume, sends chip and output are gone with it, and the three sets were retired on the same day. |
| [What a new install shows](details/defaults.md) | `#defaults` | Not built |  | A deliberate first-run state, with a test on a fresh settings folder. |
| [Gate, delay, saturator, tuner](details/builtins.md) | `#builtins` | Built |  |  |
| [Guitar fx and a pedal board](details/guitar.md) | `#guitar` | Built, waiting for Beer to try it | 171, 176, 186–197, 201, 203, 204, 212, 213, 215 | A plug-in's own parameters as rows under the board.<br>MIDI learn beyond the board. |
| [A modular synth, and LFOs on any value](details/modular.md) | `#modular` | Being built | PRs 225, 226, 231 | Built: control cables (amounts are values) and MIDI cables on a board; nodes MIDI in, MIDI to CV (mono or up to 16 voices, glide, bend), Osc, Noise, Filter, VCA, Env, LFO, Random, Slew, Follower, Voices; a board with MIDI in is an instrument; actions `board.wire`/`unwire`/`connect_midi`/`disconnect_midi`; "Modular" in Add instrument track (a starting patch); the window's ◆ and ■ ports, control cables with amount tags (drag sets it), dotted MIDI cables, the nodes in the palette; Sequencer, Quantize (song's key), CV to MIDI, MIDI out to another track (its input "From ‹track›"), "Modular sequencer" starting two tracks. To build: Math, Pitch, Audio in/out to other tracks. LFOs outside a Modular wait for a decision. |
| [A Drum machine and a Sampler](details/sampler.md) | `#sampler` | Proposal |  | All of it, once Beer has decided. |
| [Plug-in and built-in windows](details/plugins.md) | `#plugins` | Built |  |  |
| [Special delays](details/delays.md) | `#delays` | Built | 83–89 |  |
| [Special reverbs](details/reverbs.md) | `#reverbs` | Built |  | A click on the Convolution's picture to choose its file (a drop works). |
| [Arrangements](details/arrangements.md) | `#arrangements` | Built | 73, 75, 76 |  |
| [Automation rows](details/automation.md) | `#automation` | Built |  |  |
| [Folders, groups and presets](details/groups.md) | `#groups` | Built |  |  |
| [Items and their zones](details/items.md) | `#items` | Built | 68 |  |
| [Recording](details/recording.md) | `#recording` | Built | 73 | The top bar saying the record state with a sign and a word (proposed). |
| [Drop the take, record again](details/retry.md) | `#retry` | Not built |  | All of it, once Beer decides (proposal 2026-12-11). |
| [Ruler and global lanes](details/ruler.md) | `#ruler` | Built | 214 |  |
| [Take lanes and comps](details/takes.md) | `#takes` | Built |  |  |
| [Zoom, scroll, follow](details/navigation.md) | `#navigation` | Built |  |  |
| [Audio in the Editor](details/audio.md) | `#audio` | Built | 219 |  |
| [An audio item's notes to MIDI](details/tomidi.md) | `#tomidi` | Not built |  | All of it, once Beer decides (proposal 2026-12-11). |
| [Editor: piano roll and drum grid](details/editor.md) | `#editor` | Built | 25, 29, 37, 70, 154 | Controller lanes: more lanes and heights, rename, program lane (check details).<br>A note's right-click Set channel…; pitch by pad in the drum grid. |
| [Drums that follow a track](details/follow.md) | `#follow` | Built | 158, 159, 160 | The link mark before the name in the lane.<br>A promo movie from the real app (Beer asked). |
| [Playing free, the grid follows](details/free.md) | `#free` | Built |  |  |
| [Trackpad drums](details/trackpad.md) | `#trackpad` | Built, waiting for Beer to try it | 163 | Learn… and Reset for the pads.<br>Tried on a real Mac trackpad. |
| [Trackpad notes](details/trackpad-notes.md) | `#trackpad-notes` | Built, waiting for Beer to try it | 202, 205 | Tried on a real Mac trackpad. |
| [Coming from REAPER](details/reaper.md) | `#reaper` | Built | 90–97 |  |
| [Comments and the assistant](details/comments.md) | `#comments` | Built, a proposed part not |  | Reading a conversation in the Comments window, and what the assistant is sent of it (proposed). |
| [Feedback and crash reports](details/feedback.md) | `#feedback` | Built | 115, 116 |  |
| [Project templates](details/templates.md) | `#templates` | Built, waiting for Beer to try it | 169, 187, 235 | The templates folder as a setting (always ~/Music/Moody/Templates now).<br>An imported song keeps items in seconds, not bars. |
| [Properties and missing files](details/info.md) | `#info` | Built, a proposed part not | 114 | Editing values in the Properties window; Used by as a link (proposed). |
| [Render, click and Media files](details/panels.md) | `#panels` | Built | 24, 111 |  |
| [Render: dry stems, normalize, the file you made](details/renders.md) | `#renders` | Speed built; the rest a proposal | 229 | Stem fx, Normalize, waveforms and the speed readout, once Beer decides. |
| [Undo history](details/history.md) | `#history` | Built | 99, 101, 110, 112 | The window's foot shows the size in memory, not on disk.<br>Lines taken back alone are not kept after reopening.<br>Tried with Helix Native: does it drop out while loading a state? |
| [Versions of the project](details/versions.md) | `#versions` | Not built |  | All of it, once Beer decides (proposal 2026-12-11). |
| [Every pointer gesture, by place](details/interactions.md) | `#interactions` | Built |  |  |
| [How things answer the mouse](details/mouse.md) | `#mouse` | Built, a proposed part not |  | The five states and gestures on the rest of the controls (proposed). |
| [Icons](details/icons.md) | `#icons` | Built, a proposed part not |  | The icons everywhere else (proposed). |
| [Menu bar and right-click menus](details/menus.md) | `#menus` | Built |  |  |
| [Type to filter a right-click menu](details/menufilter.md) | `#menufilter` | Built | 237 |  |
| [One pointer: no tools to pick](details/tools.md) | `#tools` | Built | 149–152, 219 |  |
| [Palette](details/palette.md) | `#palette` | Built |  |  |
| [Pointer shapes](details/pointers.md) | `#pointers` | Built |  |  |
| [Open questions](details/open.md) | `#open` | Reference |  |  |
| [What came from where](details/borrowed.md) | `#borrowed` | Reference |  |  |
