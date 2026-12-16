# Recording

Builder details for the design page's `#recording` (What the window shows while it records). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

14 · Recording

## What the window shows while it records

Red means recording and nothing else.

as built top bar: proposal

- **Armed:** the header's R is red, and the track's meter shows its input. A track given *No input* (2026-12-16, [the track header](strips.md)) has no R and is never armed: nothing is recorded on it.
- **While recording** the playhead is red, the status line names the tracks in the record colour, and each armed track grows a red block from where recording began, with the waveform drawn live over it in the track's colour. A track that records MIDI grows the same block, with the notes played so far drawn over it as its item will draw them, a held note reaching the playhead (as built 2026-11-26; until then a MIDI track showed nothing until the recording was stopped).
- **Pre-roll** (2 bars by default) plays before a recording that starts from a standstill; started while playing, recording comes in at once. What comes in during pre-roll is kept, hidden behind the item's left edge, and post-roll likewise behind the right: a late start can be trimmed back in.
- **There is no count-in.** The click plays during pre-roll like any track.
- **Over an existing item** a recording lands on a second lane and opens the lanes ([Takes](takes.md)).
- **Capture** (⇧R) keeps the last minutes of input as a take, without having pressed record. The status line says how much it holds.
- **Monitoring** is a switch on each track (`track.toggle_monitor`): an armed track whose monitor is on plays its input, and disarming it by hand switches the monitor off. The setting `monitoring` says only when: tape (the default: while stopped and once punched in) or always. An armed MIDI track plays through its instrument whatever the switch.

**Decided here**

- The app's top bar says the state with a sign and a word: *●* , *○ pre-roll*, *▶*, *■*, then *· loop* and *· plays Live · 2 of 5*. In this design the buttons say it: play lit, record red, loop lit. During pre-roll the pre-roll button is red and the position counts in the record colour; the record button turns red when the take starts. An outlined record button keeps the one meaning [Top bar](top.md) gives it: a range is selected, and R would punch into it.
- The arrangement that plays is a chip in the top bar's centre ([Arrangements](arrangements.md)).
- **No count-in is added.** This page once had one in the click's menu. Pre-roll with the click playing does the same job and rolls the song with it, which is what a punch needs.
