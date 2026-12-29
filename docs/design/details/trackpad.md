# Trackpad drums

Builder details for the design page's `#trackpad` (Fingers on the trackpad play the drum track's kit). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

16c · Trackpad drums

## Fingers on the trackpad play the drum track's kit

The Mac's trackpad, cut into pads: where a finger lands picks the drum, how much of the finger touches says how loud. Played live it records as a MIDI keyboard does; with Step input it writes a step at a time. The pads play the track's own instrument through its drum map.

as built 2026-12-07, but see “As built” below

Try *Trackpad drums*, *Trackpad: step input* and *Trackpad: set pads* above. A press on a pad stands in for a finger: loudest in the pad's middle, softer towards its edge. *Pads* changes how the trackpad is cut; *Set pads* gives the pointer back, and a click on a pad then lets you choose its drum.

### What the spike found

- **The spike** (`spikes/drumpad`, 2026-12-05) is a window of its own: synthesised drums, a loop to record into, step input, a `.mid` to drop on a track. Beer tried it on his Mac (2026-12-07): *“The surface area icw the private framework is doing pretty well!”*
- **How loud comes from the contact.** Apple's private MultitouchSupport framework reports every finger about 100 times a second, with how big its contact is, with no click and no pointer over the window. A finger that lands harder spreads further in the first milliseconds; the peak over a short window, mapped through a range learnt from your own soft and hard hits, is the velocity.
- **The public way does not help, and goes** (Beer, 2026-12-07). AppKit gives every finger's position but nothing about how hard it lands; its pressure comes only while the trackpad is clicked down, one value for the whole trackpad. Clicking to drum is work, not playing.
- **What still gets in the way:** three- and four-finger gestures are the system's (Mission Control, switching apps) and no app can stop them; tap to click and two-finger scrolling still happen. Holding the pointer still keeps them where they do no harm.

### The Trackpad view

- **Turning it on.** A button *Trackpad* in the Drum grid's line, after *Drum grid*, lit while on (`trackpad.view`, in the Editor menu and the palette as *Play drums on the trackpad*, found by *pads*, *finger drumming*, *beat*; no key by default). Only a track that shows a Drum grid has it. On, the Editor's body holds, left to right, the trackpad drawn as pads, the settings, and the Drum grid as before, narrower.
- **Fingers play** (the first state): the trackpad is the pads. The pointer stays where it was; taps, clicks and scrolls on the trackpad are drums, not presses (a mouse still works as ever). The status line says *The trackpad plays EZdrummer 3 · Esc gives it back*. Esc, *Set pads*, or Moody leaving the front gives the trackpad back; the view stays.
- **The picture**, 300 wide, the trackpad's own shape (16 : 10), the edge nearest you at the bottom: the pads, each with its drum's name, lit in the track's colour as it is hit, brighter the louder, and fading in a quarter of a second. A pad that plays nothing is left empty.
- **Set pads** gives the pointer back: a click on a pad chooses it (outlined), and the settings list the map's rows as chips, and *Nothing*; a chip gives the chosen pad that drum.

### The pads, and where the setting lives

- **Pads:** *3 columns*, *2 × 3*, *2 × 4* (the first) and *3 × 4*, a segmented control at the top of the settings. Fewer pads are bigger targets for fast playing; more reach the toms and cymbals. Each layout keeps its own pads, so switching back finds them as they were.
- **What a new layout plays** is found from the map by its rows' names, as [Drums that follow](follow.md) finds them: kick at the near left, the snare beside it, toms to the right, hats and cymbals at the far edge. A piece the map does not have leaves its pad empty.
- **Kept with the drum map** (`drum-maps/<name>.toml` gains a `[pads]` table: the layout chosen and, per layout, each pad's row by name). The pads name the kit's pieces, as the rows do, so the same kit has the same pads in every project, and a project that changes its kit gets that kit's pads. General MIDI is built in: setting its pads makes a copy of your own, as a change to its rows does ([the drum map in the grid](#drum-maps)).
- **How hard is yours, not the song's:** *Settings › Trackpad*, for every project. *Soft to loud*, the range of contact learnt from the last hits, with *Learn…* (five soft taps, then five hard ones) and *Reset*; *Listen to a hit for* 12 ms (0 to 30: shorter sounds sooner, longer hears the force better); *Hold the pointer still*, on.

### Playing

- **A hit is a note** on the pad's key in the track's drum map, at the velocity of the contact, a grid step long. It goes where a note from a MIDI keyboard goes: the track hears the trackpad as well as its own input while the view is on, so the instrument plays it at once, and an armed track records it while recording ([Recording](recording.md)), as notes of the take, with the take's own quantise.
- **With Step input on** (the Editor's *Step*, [as built](editor.md)), a hit is written at the step cursor; every finger down together is a chord, one step, and the cursor moves on a step when every finger has lifted (Beer, 2026-12-07: it worked in the spike). So a chord can be built a finger at a time, which a keyboard's 50 ms does not allow. → a rest, ← back, ⌫ takes the last step back, ⇥ a tie, as with a keyboard. The settings show *Step input* as a switch too, the same one.
- **Stopped and without Step input** the drums only sound: trying a groove before recording it writes nothing.

| Input                                  | Does                                                                                            |
|----------------------------------------|-------------------------------------------------------------------------------------------------|
| A finger lands on a pad (Fingers play) | The pad's drum, as loud as the finger lands; recorded, or written at the step cursor, as above. |
| Fingers down together                  | Each plays; with Step input they are one step, which moves on once every finger has lifted.     |
| A finger that stays, moves or lifts    | Nothing: only landing plays. A resting thumb never sounds.                                      |
| Esc (Fingers play)                     | Gives the trackpad back; the view goes to Set pads.                                             |
| Click on a pad (Set pads)              | Chooses it; the settings show what it plays.                                                    |
| Click a drum's chip, a layout          | As they say; one undo step each, as a change to the drum map is.                                |

**Decided here**

- **The private framework, contact size for how loud** (Beer, 2026-12-07); the public touches and click pressure are dropped.
- **The trackpad is an input, not a recorder of its own.** The spike's loop is gone: recording, takes, punch, monitoring and step input are Moody's, and a trackpad part is plain MIDI on the drum track, edited in the Drum grid.
- **In the Drum grid, not a window of its own:** the pads need the track's drum map, and the hits are seen landing in the grid beside them.
- **Four layouts for now** (Beer, 2026-12-07: *“I'll only know after playing with it for a while”*). Any count of columns and rows, or pads of unequal size, wait for that.
- **A step moves on when every finger has lifted** (Beer, 2026-12-07), as in the spike.
- **The pads live with the drum map, the feel with the settings:** what a pad plays belongs to the kit; how hard you hit belongs to your hands.

**Open**

- **Three and four fingers:** a tip, the first time, that turning off *More Gestures* in the system's Trackpad settings lets every finger drum.
- **If macOS changes the private framework,** the button is greyed with the reason in its tip; nothing else depends on it. A Magic Trackpad should work as the built-in one; not tried yet.
- **No drum instrument on the track:** a small kit of Moody's own (the spike's synthesised drums) would let the pads sound out of the box, as [Drums that follow](follow.md) asks too.

**As built** (2026-12-07), and where it differs from the above

- All of it is there but *Learn…* and *Reset*: the range from soft to loud is learnt from your last 32 hits as you play, and starts again when Moody does. *Settings › Trackpad* has *Listen to a hit* (12 ms) and *Hold the pointer still* (on).
- The pads are kept in the map's file by their rows' names, as above; renaming a row renames it in the pads too.
- A click on a pad (a mouse's) chooses it and sounds its drum in both states; it is outlined in *Set pads*, where the settings list the map's rows as chips. Rows that do not fit in the column's height are left out (General MIDI's last ones); *Trackpad: set a pad's drum* in the palette reaches any.
- The trackpad's port is open but not listed among the MIDI inputs: no track can choose it; only the view plays it, to the Editor's track, armed or not.
- Taps and scrolls are swallowed while a finger is down and for 0.3 s after the last lifts; a mouse's go through otherwise.
- Not tried on a Mac yet by the build itself: the framework, the held pointer and how it feels need Beer's hands. The rig feeds frames as the framework gives them.

**On Linux** (2026-12-29, Beer: a helper, and the system asks first)

- Only root may read a trackpad, and Linux gives such rights to people, not to programs. A small helper, `moody-trackpad`, is started with `pkexec`: polkit asks for the person's password, or a fingerprint where its PAM stack takes one, once a run of Moody. `install.sh --no-password` leaves the question out.
- It opens the trackpads only (found in sysfs, no other device is opened), gives up root for the person who asked, and sends fingers only while it holds the trackpad from everything else (`EVIOCGRAB`). So nothing can start it and watch unnoticed, and the desktop's taps, scrolls and three- and four-finger swipes do not get in the way of playing. *Hold the pointer still* is always on there.
- It takes the trackpad once no finger is down, or the desktop would never hear that finger lift. It lets go at *Set pads*, Esc, when Moody leaves the front, ends, or has said nothing for 3 s.
- The question takes the keyboard from Moody; that is not Moody leaving the front (`Trackpad::asking`). After a no the view goes to *Set pads*, the status line says why, and *Fingers play* asks again.
- **Setting it up** (Beer, 2026-12-29: *“we should probably make it really easy”*): the `.deb` brings the helper. Elsewhere the view, where the settings are, says what the helper is and why the system asks, with *Set up…*; where the installed one is another version's, *Update…*. The button runs `install.sh --then-play` through `pkexec`, which goes on as the helper, so one password does for installing and playing. While the system asks, the view says it waits for the password; when it is done the settings are back and the status line says *The trackpad is set up*. After a no the view offers it again.
- How loud: the contact's area (major × minor axis), else the pressure; a trackpad with neither plays every hit the same.
- Tried on a real trackpad, an M1 MacBook Air with Omarchy (Beer, 2026-12-29): the area works well for how loud, and the password, Esc and *Fingers play* again do as they should.
- Touch ID on the M1 is not supported by Omarchy yet (2026-12); Moody needs no change when it is.

**To build**, each step useful alone (all built)

- **The contacts** (`moody-ui/src/trackpad.rs`, macOS): MultitouchSupport loaded at run time, its frames turned into hits: a finger that lands, the peak of its contact over the window, through the learnt range to a velocity. No window needed: tests feed it frames and assert a soft landing is quieter than a spreading one, a resting finger never hits, a finger lifted before the window ends still hits, and two trackpads' contacts are kept apart.
- **The hits as an input:** the engine hears them as a MIDI port of its own, *Trackpad*, so monitoring, recording and `Engine::set_step_midi` take them as they take a keyboard's notes. The rig asserts: a hit while the drum track is armed and recording gives a note at its map's kick key with the hit's velocity; with Step input on, two fingers down together are one step, and the cursor moves on only when both have lifted.
- **The view:** the button and `trackpad.view`, `trackpad.layout`, `trackpad.set_pad`; the picture of the pads in the kit (`kit/trackpad.rs`, a row on its sheet: a pad still, lit, chosen, empty); the pointer held while Fingers play, and the trackpad's taps and scrolls swallowed in `pointer.rs` (a mouse's still go through). In the table of gestures: `TRACKPAD_PAD` Click (Set pads), `Escape` while Fingers play. Fingers are not the pointer and have no line; the view says what they do.
- **The pads in the drum map file** (`drummap.rs`: `[pads]` read and written, the defaults by name) and *Settings › Trackpad*.
- In the mock: the three states above.

**In the code**

- Built: `crates/moody-ui/src/trackpad/` (`mod.rs` from frames to hits, `LEARNT_FROM` 32, `AFTER_LIFT` 0.3 s; `mac.rs` the framework and holding the pointer, `linux.rs` the helper's frames, `STILL` 8 ms); `crates/moody-trackpad` the helper (`evdev.rs` the kernel's events, `lib.rs` what the two say to each other) and `packaging/linux/trackpad` its polkit policy and installer; `editor/trackpad.rs` (the view, `COLUMN` 528 pt: picture 300, settings 200); `kit/trackpad.rs` (`ASPECT` 1.6, a flash 0.25 s); `drummap.rs` `MapPads`; `TrackpadIn` and `Engine::set_trackpad` in `moody-engine`; `TRACKPAD_PORT` in `moody-model`; window tests in `moody-ui/tests/it/trackpad.rs`.
- The spike: `spikes/drumpad` on branch `claude/project-thread-yyf7vk` (`src/mac.rs`: the framework, the 96-byte contact, holding the pointer; `src/touch.rs`: from frames to hits, the learnt range).
- Used as built: `MidiIn` in `crates/moody-model/src/midi.rs`; step input in `crates/moody-ui/src/editor/step.rs` and `Engine::set_step_midi`; drum maps in `crates/moody-ui/src/drummap.rs` and `editor/maps.rs`; an AppKit event monitor as `menubar.rs` `watch_keys` has one. The mock: `mock/20-trackpad.js`.
