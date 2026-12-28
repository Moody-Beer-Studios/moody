# Prepare for sharing

A proposal on the design page, `#sharing` (2026-12-28, issues #416 and #417). Mock part
`window-layout/mock/55-sharing.js`, demos `share`, `sharelost`, `sharedone`, `shareother` and `shareback`.

## The copy

- The project as it is now, unsaved changes included, saved into a temporary folder with every source and every file of an fx
  copied in and named from the folder (`Store::source_path`, `Project::move_fx_files`: what Collect does, on a copy). No id
  changes. The history, the journal, the freezes' cache and what nothing plays stay out.
- One `.zip`, its files stored rather than packed (recordings hardly shrink), written under a hidden name and
  given its own when whole. No new dependency: `flate2` has the checksum. Files over 4 GB need ZIP64.
- **The check** unpacks it into another folder, opens it with `Store::open`, and asks for every path: relative,
  inside the folder, there and with the hash it had. What it finds is what the window says.
- *Read me.txt* lists the plug-ins with their versions, the tracks they are on, and what is missing.

## Printed audio

- A print is what a freeze renders (`freeze::job`): the track through its fx, before its fader, pan and sends, in time with the
  timeline and with its tail. So it is mixed as the track is, and nothing is heard twice: a track plays its print or
  itself.
- Unlike a freeze it is part of the song: its file is in the project's folder, and the track can be edited.
  `TrackProps::print`: the file, the key it was made with (`freeze::key`) and what plays (by itself, live or the print).
- By itself a track plays its print when a plug-in it hears cannot run, and else live. The engine and renders then
  take it as a frozen track (`freeze::heard`).
- A key that no longer fits is an old print. It still plays, and its sign is red.
- What cannot be frozen cannot be printed: a track that others send to, the master. The window names those.

## To build

- The rig and the engine: a project packed, its originals deleted, opened under another home, renders byte for
  byte what it did. A printed track renders within its file's last bit of the live one, with sends, with a tail past the
  last item and beside a track with latency; with the plug-in there the print is not heard as well.
- The working project's document, folder and undo are the same before and after.
