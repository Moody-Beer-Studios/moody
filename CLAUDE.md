# Moody

A DAW in Rust. The design is in `docs/` (SPEC, DESIGN, ARCHITECTURE, ROADMAP). The window
is egui (eframe), drawn almost entirely by hand with a painter in `crates/moody-ui`.

## The design page

How the window looks and behaves is designed in an artifact, "Moody Window Layout"
(https://claude.ai/artifact/J34MeavF4a18xnHGDh5W5x): a board of every feature, each a short card
with the design first (a live mock of the window, in that feature's states), then what it is, the
decisions and the open design questions. It is the source of truth for the design and the place
to iterate: the user comments on it in Claude Desktop, and the reply fixes it there.
`docs/design/window-layout/` is a copy of its files (its `README.md` says what each holds).

**The page holds designs only, never what is built.** Three places, three jobs:

- **The page** (`features/<id>.html`, one card per feature): what the user decides. A card's
  status is `proposal` (waiting on the user), `part` (decided, a part still proposed) or
  `decided`. Each `Decided` line has its date; the page's decision log is made of them.
- **`docs/design/STATUS.md`**: what is built of each feature, its PRs and what is still to
  build. A PR that builds part of a feature updates its row in the same PR, and does not touch
  the page.
- **`docs/design/details/<id>.md`**: the details for whoever builds it: sizes, the code ("In the
  code"), gestures, what the rig should assert ("To build"). A PR that changes those updates it.

The page is only published when the design changes: a new proposal, a decision, a changed design.

- **A new feature starts as a proposal**: a new card `features/<id>.html` with
  `data-status="proposal"` and its id in `features/list.json`; its mock states in a new part
  `mock/NN-<id>.js` (a `<script>` line in `index.html`) and its `DEMOS` named on the card's
  buttons; its details in `details/<id>.md`; a row in `STATUS.md`. When the user decides, the
  status becomes `decided` and the decisions go into the card's `Decided` list.
- **Pull before editing**: read the artifact's files with the Artifact tool (`paths`: every
  file), then `tools/design-pull.sh <the folder it saved them in> <version>`. Git then shows
  what comments changed since the last pull.
- **Edit the files in the folder**, look at them locally (the `design-page` launch
  configuration serves `docs/design`; open `/window-layout/#<id>`), then publish only the files
  you changed, in patch mode (never "replace"): a card, `list.json`, a mock part. Threads working
  on different features then never touch the same file. A publish over a version that is no
  longer live is refused: get the live version; if nobody else changed your files, publish
  again with it, otherwise pull and redo your change.
- After publishing, put the version in the folder's `README.md` and commit.

A proposal big enough to stand alone has a page of its own, kept the same way (the artifact is
the source of truth, its folder a copy, its `README.md` the version):

- "Moody Track Strips" (https://claude.ai/artifact/GGfS3PZ1MnUPUTMtuw2Ro9), copy in
  `docs/design/track-strips/`: track headers that do the mixer's work, so that the mixer panel
  can go. A proposal, not built. The Window Layout page's `#strips` points to it.
- "Track Headers Compared" (https://claude.ai/artifact/Squy5BtkA9NgVvpzYeZAjn), copy in
  `docs/design/track-headers/`: a study of other DAWs' headers, and in `#try` the track header
  as settled on 2026-12-14, which replaces the strips page's header. `details/strips.md` has
  what is built of it.
- `docs/design/track-controls/` (no artifact: Beer edits its `index.html` on his Mac): the
  refinement of that header of 2026-12-15, *Original* against *Proposal* in one page. The
  Proposal (the `.new` styles and the functions they go with) is the reference for the
  header's look from then on; `details/strips.md` has what is built of it.

Every pointer gesture the app answers is a line of one table in the code,
`crates/moody-ui/src/gestures` (see "The pointer and the table of gestures" below). A second
artifact, "Moody Pointer Gestures" (https://claude.ai/artifact/4Dz4LKhwtcPTJpy73EbfaQ),
exported to `docs/design/pointer-gestures.html`, is that table as a page: a grid of every
place against the gestures, and every line to filter. It is written from the table, never by
hand: `tools/gestures.sh` writes the export and `target/tmp/gestures/artifact.html`, which is
published to the artifact; the comment at the top of the export then gets the new version
and date. The design page's card `interactions` (and `details/interactions.md`) has what follows
from the list.

- Never let the folder and the artifact part: a change to the design page is published to
  the artifact and committed in the folder as the same files. A change to the gesture list
  goes to the table in the code, then `tools/gestures.sh` writes it; never edit
  `pointer-gestures.html` by hand. The comment at its top, and the design page's `README.md`,
  say which version each is and when it was taken.
- Pull, publish and commit after each significant change to the page (a new card, a
  decision), not on every small iteration. The commit message names the cards that changed.
- A brief for an agent that builds part of the window names the feature by its id (`takes`)
  and the commit of the folder. The agent reads `features/<id>.html`, `details/<id>.md` and its
  row in `STATUS.md`. A details file ends with "In the code" (the files and constants its
  numbers come from) and, for what is not built, "To build" (actions, what the rig should
  assert, the mock's state that shows it).
- Where `details/<id>.md` and the app disagree, say so in the report instead of picking one.

## The user docs

`site/docs/` is what people who use Moody read: a page per job, published with each release.
**A change that someone using Moody would notice updates these pages in the same pull request**:
a new feature, a changed key, menu line, setting or default, something removed, a limit that is
gone. A change that needs none (inside the code, a fix that makes the app do what the docs
already say) says so in the pull request in one line.

- Search all the pages for what changed (`grep -rn … site/`), not only the page you would
  expect: a sentence that is now wrong is worse than one that is missing.
- Write short and plain, in Beer's first person where someone speaks, with the names the app
  shows. Describe what is built, never a proposal.
- `tools/site.sh` makes the pictures in `site/img` and the tables in `keys.html` from the app: run
  it when a key, a gesture or something in a picture changed, and look at what it wrote. The
  live windows are a copy of the design page's mock (`site/demo/README.md`).
- Look at the page (`python3 -m http.server -d site 8000`).
- The site is published from the release's commit (`docs/RELEASING.md`), so master's pages may
  describe what the next release brings.

`site/last-orders/` is a page of its own: a 3D grand that plays a piece and can be played, with Moody's
Piano as its sound (`crates/moody-piano-web`, built into `site/live`). three.js (MIT) and the faces (OFL)
are in its folder. `tools/last-orders.sh` writes its score and recording: run it when the piece changes.

## Tests

`tools/check.sh` runs what runs before every commit: `cargo fmt --all --check`, `cargo deny
check licenses sources` with the notices' freshness, `cargo test --workspace` and `cargo
clippy --workspace --all-targets`, and prints only the failures, the warnings and the counts
(logs in `target/check/`). All four must be clean.
`tools/check.sh --quick moody-ui` tests and lints one crate. `--verbose` also prints each step's
output and how long it took (CI's `verbose` input, for a manual run).

CI (`.github/workflows/ci.yml`) runs that on every push to master, on Linux, Windows and macOS,
and on every pull request, on Linux. rustfmt, the licences and the web's builds run on Linux alone
(`--system` leaves them out), and the pictures there and on Windows are at one pixel per point
(`MOODY_LOOK_COARSE`), without debug info in the build. A pull request also gets Windows or macOS where its change
can well behave differently there: `tools/ci-systems.sh origin/master` says which, and holds the
lists. One that changes only `docs/`, `site/` or the notes at the top is not built: its Linux check
passes at once. That script's `docs` list says which files; a test or a build that starts to read one
takes it off the list. What has passed on a system is not checked there again while the code is the
same (`tools/ci-passed.sh`): after most merges master only builds, on Linux, for the cache that pull
requests start from (on Windows and macOS too when a dependency or Rust changed). A run by hand checks everything. Only Linux has to pass to merge, but wait for the others where they run: they were asked
for with reason. When a change may differ there in a way the script cannot see (paths and their
slashes, a new symbol character, which Windows may have no font for), start all three by hand:
`gh workflow run ci.yml --ref <branch>`, or where only `gh api` works, `gh api -X POST
repos/Moody-Beer-Studios/moody/actions/workflows/ci.yml/dispatches -f ref=<branch>`.
A red run on master is for whoever's merge broke it to fix, before the next release.
Master takes changes only through a pull request, never a push or a force push (a ruleset).
The Release workflow starts only on a `v*` tag or by hand (`docs/RELEASING.md`).

Each crate's integration tests are one binary, `tests/it/`: `main.rs` declares each file
as a module, and shared helpers (`rig` in moody-ui, `common` in moody-plugins) are modules
of it too, used with `use crate::rig::*`. Tests of all modules run side by side in one
process, so a test keeps its files in folders named after it, never in shared ones. A new
test file is a new `mod` line in `main.rs`, not a new binary. The plug-in editor tests
(`moody-ui/tests/editors.rs`, `moody-plugins/tests/editor.rs`) are binaries of their own
because AppKit wants the main thread.

- One module: `cargo test -p moody-core --test it takes::`
- One test: `cargo test -p moody-ui --test it window::items::escape_cancels_a_drag`
  (or any part of its name)

The window tests in `crates/moody-ui/tests/it` drive the real `App::frame` code with a
simulated pointer and keyboard, without a window or an audio device:

- `rig/mod.rs` is the rig: open a window with files (`Rig::new`, `Rig::with_tracks`,
  `Rig::open_with_files`), press, drag, type, and reach states that are otherwise hard to
  reach (`record` makes a recording without a device, so take lanes and comps can be set
  up in a test).
- `rig/windows.rs` is for what the app shows in a second window of the system (a panel
  that left the main one): `rig.own_windows()` gives the rig windows, `rig.enter("Mixer")`
  puts the pointer, the keys, `texts` and `look` in one, `rig.leave()` goes back.
- `window/` checks what gestures do to the project, the selection and undo, a module per
  subject (`items`, `tracks`, `takes`, `lanes`, `transport`, `palette`, `menus`,
  `project`, `mixer`); the helpers they share are in `window/mod.rs`.
- `look.rs` renders states worth seeing and is the place for examples of looking.

A window test reaches a place through the rig and `app.layout()` (`rig.head(row)`,
`rig.strip(n)`, `rig.at(secs, row, part)`, the rects of the layout), never through numbers
added to `lanes.left()` or other offsets of its own: six tests once broke on a change of
the header's width because of that.

The dev profile optimises the dependencies and `moody-dsp`, `moody-engine` and
`moody-analysis` (see `Cargo.toml`): the tests run in under half the time. To step through
any of them in a debugger, build without: `--config tools/debug.toml` on any cargo command,
`tools/check.sh --debug`, or the `debug` input of the CI workflow.

The dev profile leaves debug info unpacked (see `Cargo.toml`): packing took most of a rebuild
on macOS. The loose files pile up with every build, and once filled `target/debug/deps` until
window tests timed out with "the audio never finished loading": `tools/check.sh` clears them
past 20 000, and says when the folder has grown too big otherwise.

## The pointer and the table of gestures

Two modules are the only way a gesture reaches the code, so that two things cannot answer
one press and a gesture cannot get a second meaning unnoticed:

- `pointer.rs` reads the pointer, the wheel and dropped files once a frame. A part of the
  window asks for its pointer by name (`App::pointer_in(Part, rect)`): what lies over the
  window has it whole, a press is given out once, and the part it went to holds the pointer
  until the button is let go. No other file asks egui for the pointer (a test holds that).
- `gestures/` is the table: a line per place, kind of gesture, tools and keys, saying what
  it does, in a file per zone. The handler that takes a press names the place it landed on
  (`press_on`) and says what the press turned out to be (`does(Kind::Click | Double | Drag)`);
  a right click, the wheel and a drop are said with `did(place, kind)`. The line for the
  tool held and the keys down is looked up, and a gesture with no line, or with a line that
  says nothing happens there, is refused: a panic in the rig, a message in the app. So is a
  press that a part took and that named no place.
- The keys of a click, a double click and a drag are those down at the press. A handler
  that reads a key later (`⌘` against snapping in every frame, `⌥` at a release) says the
  gesture with `does_live(kind, CMD)`: that key then counts as it is now. A new handler
  that reads `mods` after the press names the key the same way.

To add a gesture or change what one does:

1. Change its line in `gestures/<zone>.rs` first (`on(places, kind, tools, keys, "what it
   does")`, or `nothing(.., "why it is free")`). `cargo test -p moody-ui --lib gestures`
   fails, naming both, when two lines could answer the same place, gesture, tool and keys:
   that is the moment to decide which meaning stays.
2. Then the handler: `press_on` where the press is taken, `does` or `did` just before it acts.
3. `tools/gestures.sh` writes the list from the table; publish it and commit the export
   with the change.
4. Where the change touches what the design page's `interactions` concludes (what a
   key means, where two meanings meet, what is free), change that section too.

A `⌃`-press alone is a right click: in the timeline it reaches only an item, a take and
empty lane space with the Select tool (where a `⌃`-drag means something); everywhere else
it is swallowed in `begin_frame` and only opens the menu on release.

## The kit: the window's components

`crates/moody-draw/src/kit/` is the component library (in moody-draw, with the theme and the
built-ins' pictures, so that a page on the web draws them too; moody-ui names it `crate::kit`): icons, buttons (icon, letter, word,
icon with a label, chip, a group's ground, eye, fold, close, bypass), the pan knob, the
fader, the level meter, a labelled value, the box a value is typed in and a filter, a
form's controls, menus and the tooltip, each drawn as the design page has it. `kit/mod.rs` lists them with the page's section and whether each is
as built or a proposal ready to adopt; each file says how to adopt its proposal.

- A component only paints: the zone takes the pointer (`pointer_in`), names the place in
  the table of gestures, and passes a `State` (`State::at`) and the value. A component
  never reads the pointer, so a gesture still has one line in the table.
- A zone that draws a control the kit has uses the kit's, never a copy with its own
  sizes or colours. A control the design gives that the kit lacks goes into the kit first,
  with a row on its sheet (`kit/sheet.rs`), then into the zone.
- moody-draw reads no file, starts no thread and asks egui for no pointer: what does goes in
  moody-ui (the tooltip, which reads the zone's pointer, is `moody-ui/src/kit/tooltip.rs`; a
  user's theme file is read in `moody-ui/src/theme.rs`). `cargo check -p moody-draw --target
  wasm32-unknown-unknown` holds that it still builds for the web.
- `crates/moody-web` puts a built-in's panel and sound on a web page with moody-draw and
  moody-dsp: a plain C ABI, no wasm-bindgen, the page's WebGL and AudioWorklet in
  `crates/moody-web/page`. `tools/web.sh --serve` builds it into `target/web` and serves it;
  `--site` into `site/live` (not committed), for the docs' "Try it live" (`site/docs/try.js`,
  at the settings `try.json` has from the docs' demos).
- `crates/moody-page` is the whole app on a page (`wasm32-wasip1-threads`, see ARCHITECTURE §3):
  `tools/page.sh --serve [SONG]` builds and serves it, with a project's folder to open. There
  `std::process::id()`, `std::env::temp_dir()` and `fs::canonicalize` panic or fail: use
  `moody_model::system` and `moody_core::canonical`. In moody-ui, `eframe` stands for `egui` alone
  there, so what needs eframe's window goes behind `cfg(not(target_family = "wasm"))`.
- `cargo test -p moody-ui --test it kit::` renders the sheet, every component in every
  state, to `target/tmp/look/kit/dark.png` and `light.png`. Look at the row you changed
  (a crop, not the whole sheet).

## Look at what you change in the window

A test that passes says the right action ran. It does not say the result looks right:
text covered by a waveform, a background over the grid or a label clipped by a button
all pass. So any change to what the window draws is not done until you have looked at
it, and your report says what you saw and what you only tested.

The rig renders the real frame offscreen through wgpu, the way the window would, with no
window, display or screen control. Use the cheapest way that answers the question:

1. **Text** (almost free): `rig.texts()` lists every piece of text drawn with its rect;
   `rig.texts_in(rect)` gives the text inside a rect. Use it for labels, names, values,
   and to assert them.
2. **A close-up** (a few hundred tokens): `rig.look_at("name", rect)` writes the part of
   the window in `rect` at full Retina resolution. `rig.item_rect(row, n)`,
   `rig.row_rect(row)` and the rects of `rig.app.layout()` are ready-made. Use it for
   handles, fades, overlaps, colours.
3. **The whole window** (about 1 700 tokens): `rig.look("name")` writes 1440 × 900. Use it
   only when the layout as a whole is the question.

Pictures go to `target/tmp/look/<test>/<name>.png`; open them with the Read tool. To see
how an existing test leaves the window, without changing it:
`MOODY_LOOK=1 cargo test -p moody-ui --test it <test name>` writes `end.png` (or
`failed.png` when the test fails) for every rig in it.

For a look that is not worth keeping, add a test to `tests/it/look.rs`, look, and remove it
before committing. A look that shows something worth guarding becomes an assertion on
`texts_in` or on the project.

The rig uses the system's fonts as the real window does, and a character that no font
has fails the test instead of drawing a box.

## Listen to what you change in the engine

Nothing plays in a test, but what would be played can be written down, measured and
looked at. `crates/moody-engine/tests/it/hear.rs` does that for any stretch of sound a
test has (an offline render, or `engine.advance_heard` on the simulated device):

1. **A measure** (free): `splatter_db(x, rate, above_hz)` is the most that sounds above a
   pitch. Feed the engine a sound whose outcome can be told beforehand (a steady sine has
   nothing far above its pitch) and assert it: a click reads tens of dB over a clean glide.
   `rms_db` for levels and tails.
2. **A picture** (about 400 tokens): `hear(test, name, interleaved, rate)` writes
   `target/tmp/listen/<test>/<name>.png`, the waveform over its spectrogram. A click is a
   line from top to bottom, a tail a smear fading to the right. Open it with the Read tool.
3. **The sound itself**, for the user: the same call writes `<name>.wav` beside it.

`tests/it/listen.rs` is the listening pack: the cases ears should judge, each asserted
too. A change to what the engine plays adds its case there, and the report says which
files to listen to. `cargo test -p moody-engine --test it listen::` writes them all.

## What the rig cannot tell you

- Sound: nothing plays, and a measure is not an ear: whether it sounds *good* (a reverb, a
  stretch, a fade's length) is the user's to say, from the listening pack.
- Feel: timing, glide, trackpad and wheel behaviour, and real devices (the Helix, the
  microphone) need the running app and the user's hands. Say so instead of claiming it.
- The running app can be checked with computer use, but it fails while the display is
  locked and cannot send ⌥-gestures. Prefer the rig.

## Rules for agents

- Never open a real audio device: tests use the simulated one (`Rig::simulated`,
  `moody_engine::sim`).
- The `moody` binary may be run as a window to measure or check something the rig cannot
  show, on the simulated device (`MOODY_DEVICE=sim`) and on a copy of a project, never on
  the user's own project folder. Quit it when done.
- Third-party plug-ins may be loaded. In the tests (the rig, `Studio::new`) they run in the
  test's process: one that crashes takes the run with it. The app hosts each in a helper
  process of its own (`MOODY_PLUGIN_HOST=process` for its own process).
- No new dependencies or installs without asking. A dependency must pass `cargo deny check
  licenses` (`deny.toml`): Moody is GPL-3.0-or-later, contributions too, but its
  dependencies stay permissive: copyleft (GPL, LGPL, MPL) is not taken. After a change to Cargo.lock, `tools/licences.sh` writes the About window's
  notices again (`tools/check.sh` says when they are stale; it needs cargo-deny, and the
  script cargo-about).
- Every dependency's version, and the reason it is taken, is said once, in the root
  `Cargo.toml`'s `[workspace.dependencies]` (Moody's own crates too). A crate names it with
  `dep.workspace = true`, or `dep = { workspace = true, features = [..] }` for features of its
  own; never a version or a path in a crate's `Cargo.toml`.
- Do not edit `docs/OBSERVATIONS.md`.
- This repository is public (Moody-Beer-Studios/moody): write nothing here that may not be read
  by anyone. Outside pull requests are welcome (CONTRIBUTING.md) and are merged like any other.
- Commit messages end with a `Co-Authored-By:` line for the model that wrote the change. A
  subagent working under a Fable orchestrator uses `Co-Authored-By: Claude Fable 5.2
  <noreply@anthropic.com>`; an agent working on its own uses its own model's line.
- rustfmt's `max_width` is 130. Comments are terse and say why. British spelling. Test
  names are sentences.

## Briefs for subagents

A subagent that changes the window gets this section in its brief: it looks at its
change with the rig before it reports, and its report says what it saw.
