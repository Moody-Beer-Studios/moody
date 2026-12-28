# Prepare for sharing

On the design page, `#sharing` (decided 2026-12-29, issues #416 and #417). Mock part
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

## In the code

- `moody-core/src/share.rs`: `Pack::of` says what goes in and what is missing, `make` writes the archive, unpacks and
  opens it, and gives it its name; `read_me` is the list. `moody-core/src/zip.rs` writes and reads the archive.
- `Plugins::needed` (moody-plugins): each plug-in once, those on pedal boards too, with its version where it is installed.
- `moody-ui/src/sharing.rs`: the window (`project.share`), 640 wide, over the main one. It makes the file on a thread
  of its own; Cancel or closing the window stops that, and nothing is left. *Change…* is there on macOS only, where Moody
  has the system's chooser; elsewhere the file goes to the desktop, or beside the project without one.
- A frozen track goes along live: its freeze is this computer's cache.
- Tests: `moody-core/tests/it/share.rs`, `moody-ui/tests/it/sharing.rs`, `moody/tests/render.rs` (the same bytes rendered
  under another home).

## To build

- The tick *Print these tracks to audio too* and all of *Printed audio* (#417).
- A printed track renders within its file's last bit of the live one, with sends, with a tail past the last item and beside a
  track with latency; with the plug-in there the print is not heard as well.
