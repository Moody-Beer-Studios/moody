# New versions of Moody

Builder details for the design page's `#updates` (Moody keeps itself up to date, and says what changed).
A proposal of 2026-12-18; nothing is built.

## The flow

1. **First start** (no `updates` key in `settings.toml`): a card 352 wide, 14 from the window's right edge and
   12 over the status line, panel ground, radius 8, the shadow of the floats. Title *New versions of Moody* in
   13-point 600; two short paragraphs; *Settings → Updates can change this later.* in 11-point faint; *Not now*
   and *Keep Moody up to date* (lit) at the right. Not modal: the window works around it, it waits until
   answered. Either answer writes `updates.check` (`"daily"` or `"never"`) and the status line says so.
2. **The check**: at start, and every 24 hours while running, one `GET
   https://api.github.com/repos/Moody-Beer-Studios/moody/releases` (the list, so pre-releases are seen) with
   `User-Agent: Moody/<version>`, no other header, no cookie. The newest release whose tag is a higher semver
   than the running one and that carries the update asset for this platform is taken. Failures are a line in
   the log, nothing in the window; the next try is the next day.
3. **The download**, on a thread of its own (ureq, as the reports use): the platform's update asset and its
   `.sig` into the cache folder (`~/Library/Caches/Moody/update`, `%LOCALAPPDATA%\Moody\Cache\update`,
   `~/.cache/moody/update`). The signature is checked with ring's ed25519 against the public key compiled
   in (`crates/moody-update/src/key.rs`). A file that fails is deleted and logged; that version is not tried
   again.
4. **Ready**: the status line's message says *Moody X is ready: it installs when you restart* once, and an
   icon stays after the message: an arrow into a tray (14 points, the accent) with a 5-point accent dot at
   its top right, no words; tooltip *Moody X is ready*. A click opens a card 300 wide over it (the floats'
   panel, radius 8): *Moody X is ready* in 13-point 600, *Downloaded and checked. It installs when Moody
   restarts; your project opens again where you left it.*, then *Skip this version* (11-point faint, at the
   left; `updates.skip = "X"`), *What's new* (What's changed on that version's notes, from the release's
   body) and *Restart now* (lit). Esc or a press beside it folds it. *Restart now* is refused while
   recording, with the reason. (Beer, 2026-12-18: an icon, not a line of text.)
5. **The swap**, at quit (whatever quits Moody: *Restart now*, ⌘Q, the window's close), after the project is saved.
   Moody starts a small helper (the `moody` binary itself, `moody --apply-update <dir>`, copied to the cache
   first so it does not replace the file it runs from), quits, and the helper waits for its process to end:
   - **macOS**: the asset is `Moody-X-macos-universal.app.tar.gz` (the signed, notarised app). Unpacked next
     to the running bundle's folder, its code signature checked (`codesign --verify --deep --strict`), the
     old bundle renamed `Moody.app.previous` in the cache, the new one moved in, the quarantine attribute
     not set (the download never had it). Started again with `open -n` when the restart was asked for.
   - **Windows**: the asset is the setup `.exe` (per user, `PrivilegesRequired=lowest`: no UAC prompt). Run
     with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`, then Moody started again.
     Inno Setup keeps the uninstaller right, so this is the install, not a copy.
   - **Linux**, an install from the `.tar.gz` under `~/.local`: the asset is that tarball. Its files are
     written beside the old ones and renamed over them (a running binary can be replaced on Linux). Under
     `/usr` (the `.deb`) Moody can't write: the dimmed icon.
6. **The first start of the new version** writes `updates.last_run = "X"`; Moody then deletes the previous
   copy. A start that finds the previous copy and no `last_run` of the new one (it crashed before getting
   there twice) puts the previous one back and says *Went back to Y: X did not start. The log is in Help →
   Show Moody's logs*.
7. **What's changed** opens once when `last_run` is older than the running version (and `show_notes` is on): the sections of
   `CHANGELOG.md` (compiled in with `include_str!`) from the running version down to, not including,
   `last_run`. The About window's frame, 600 wide, as tall as it needs up to 560; a version's heading in
   13-point 600 with its date faint beside it, its line, then *New*, *Better*, *Fixed* as 11-point faint
   capitals over their lists. The notes are a little Markdown: **bold**, `code`, `[words](url)` (accent,
   underlined; a click opens the browser, a relative url is taken from the website,
   `https://moody-beer-studios.github.io/`) and a list item that is only `![caption](changelog/X/name.png)`,
   a picture the width of the text with its caption under it in 11-point faint (Beer, 2026-12-18: links and
   images). The pictures sit in `changelog/<version>/` beside `CHANGELOG.md`, made with the rig
   (`rig.look_at`) at 2× and kept under about 100 KB each; the build compiles in those of the last few
   versions, and older notes show a link to the website for their pictures. Foot: *Help → What's changed shows this again* and *Close*. Esc, ⏎ and a
   click beside it close it. Help → *What's changed* (`updates.news`) shows the running version's.
   Opened from the update's card (*What's new*) before it is installed, the foot says *Not installed yet: Moody Y
   is running* and has *Later* and *Restart and install* (lit; ⏎), or *Download…* for a copy that can't replace
   itself (Beer, 2026-12-18).

**A copy that can't replace itself**: run from the disk image or translocated (macOS puts an app downloaded
and opened in place under a random read-only path), installed by the `.deb`, or a folder Moody can't write.
It still checks (if allowed) and shows the icon dimmed, without the dot; its card says *Moody X is out*, why
this copy can't replace itself and what to do (*Drag Moody to Applications*), with *What's new* and
*Download…* (the release page).

## Settings → Updates

`settings.toml`, section `[updates]`: `check = "daily" | "never"`, `install = "restart" | "ask"`, `show_notes = true | false` (*Only when I
say*: the icon stays, the swap happens only from *Restart now*), `skip`, `last_run`, `last_check` (a time).
At the top, under the section's heading, plain text (not a field): *Moody Y* in 13-point 500, and under it
only when this copy can't install updates itself, why and what to do (Beer, 2026-12-18: the version looked like
a field, and where the app is is of no interest otherwise).
Rows: *Look for new versions*, *Install updates* (*When Moody restarts*, *Only when I say*; Beer, 2026-12-18: not "goes in"), *After an update* (*Show what's changed*, *Don't show*: `show_notes`, whether What's changed opens
by itself after an update; Help still has it; Beer, 2026-12-18), *Last looked* with *Look now* (`updates.check`).

## About Moody

The About window's list gets a first row, over the components: *What's changed*, *every version's notes*
in 11-point faint. Picked, the right pane shows every version's notes up to the running one, newest first,
as What's changed draws them. The version in its head is the full one (*0.1.0-alpha.2*). (Beer, 2026-12-18.)
The filter moves from the head into the left column, under that row and over the components it filters
(*Filter by name or licence*, 26 high, 12 in from the column's sides); the head keeps only the title and
the version (Beer, 2026-12-18).

## The release

`CHANGELOG.md` at the root: `## X — date` (an `h2` per version, newest first), a line, then `### New`,
`### Better`, `### Fixed`. The release workflow puts the version's section in the release notes, so both read
one text. The workflow makes per platform: `Moody-X-macos-universal.app.tar.gz`, the Windows setup `.exe`,
the two Linux `.tar.gz` (as now), and a `.sig` beside each: ed25519 over the file's bytes, made with a
secret `UPDATE_SIGNING_KEY` (the private key, PKCS#8 in base64), by the `sign` binary of `moody-update`, so no new tool
is needed on the runners. A release without the secret is refused, as one without the
Apple secrets is. The key pair is made once by Beer on his Mac (`cargo run -p moody-update --bin keygen`); the
public half is committed, the private half goes into the secret and a password manager. Losing it means a
release that ships a new key by hand.

## In the code

Nothing yet. A new crate `crates/moody-update` (no window code: check, download, verify, swap, the helper's
entry), used by `crates/moody` (the `--apply-update` argument) and `crates/moody-ui` (the card, the icon and its card, the
What's changed window, the settings). Already in the lock: `ureq`, `ring`, `flate2`. Unpacking the `.tar.gz` needs `tar` (MIT/Apache), a new
dependency to ask Beer about, or the system's `tar`, which macOS and Linux both have.

## To build

- The crate, with tests that verify a signed file, refuse a changed byte and a wrong key, and order versions
  (`0.1.0-alpha.2` > `0.1.0-alpha.1`, `0.1.0` > `0.1.0-alpha.9`).
- The swap per platform, tested on a fake install in a test folder (a fake `Moody.app`, a fake `~/.local`).
- The rig: the first-start card on a fresh settings folder and its two answers; the icon and its card from a ready update
  (a state the rig sets, no network); its menu; What's changed after a `last_run` that is older; Settings →
  Updates. Mock states: `upask`, `upready`, `upreadyopen`, `upahead`, `upnews`, `upabout`, `upsetout`, `upsettings`, `upout`.
- The release workflow: the `.app.tar.gz`, the signatures, the notes from `CHANGELOG.md`; a dry run.
