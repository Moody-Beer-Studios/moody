# Contributing to Moody

Thanks for wanting to help. Moody is mostly made by me, for how I make music, and it moves
fast. That makes a few things easier for both of us:

- **Small things** (a bug fix, a typo, a clearer message, a build fix for your system): just
  open a pull request.
- **Anything bigger** (a new feature, a change to how something looks or behaves): open an
  [issue](../../issues) first and describe what you have in mind. Moody follows a design I
  keep working on, so I'd rather we agree on it before you spend an evening on it.

Not every pull request will be merged, but I read them all.

## Building and checking

You need the latest stable Rust, and on Linux the ALSA headers (`libasound2-dev` on Debian and
Ubuntu). `cargo run --release` builds and starts Moody. Windows needs a little more:
see [below](#on-windows).

Before you send a change, run:

```sh
tools/check.sh
```

It runs what every commit has to pass: `cargo fmt --all --check`, `cargo deny check licenses
sources`, `cargo test --workspace` and `cargo clippy --workspace --all-targets`, and prints only
what failed. `tools/check.sh --quick moody-ui` checks one crate. The same check runs on your
pull request, on Linux, and on Windows and macOS when the change may behave differently there.

The check needs cargo-deny (`cargo install --locked cargo-deny`), and builds the web's part only
with its target there (`rustup target add wasm32-unknown-unknown`).

### On Windows

Build it in Windows itself, not in WSL, which has no direct way to your audio interface, MIDI
ports or Windows plug-ins. You need:

- Visual Studio or its Build Tools, with the workload "Desktop development with C++". Keep the
  Windows SDK ticked: without it Rust says `link.exe` was not found, even when it is there.
- Rust's MSVC toolchain, which is what CI and the releases use. If `rustup show` says yours is
  `windows-gnu` (it stops at `dlltool.exe`: program not found), switch for this folder alone:

  ```sh
  rustup toolchain install stable-x86_64-pc-windows-msvc
  rustup override set stable-x86_64-pc-windows-msvc
  ```

`cargo run --release` works in any terminal. Run `tools/check.sh` and the tests in Git Bash: a few
start its `sleep`.

The window tests draw with Windows' software renderer. If they crash (`STATUS_ACCESS_VIOLATION`),
draw with your graphics card: `WGPU_BACKEND=vulkan tools/check.sh`.

### What to keep to

A few things that keep the code the way it is:

- No new dependencies without asking first. Ones that are taken are listed once, with the
  reason, in the root `Cargo.toml`, and must not be copyleft (see `deny.toml`).
- Window changes come with a window test (`crates/moody-ui/tests/it`), engine changes with an
  engine test. Tests never open a real audio device.
- A change people will notice comes with its lines in the docs (`site/docs`, plain HTML). If
  you're not sure where they go, say so in the pull request and I'll help.
- British spelling, terse comments that say why, test names that are sentences.
- `rustfmt.toml` sets the line width to 130.

Your pull request should start from the latest `master`. It gets merged by squashing, so its
commits don't need to be tidy. You don't need to update `CHANGELOG.md`; I do that when I
release.

## Licence

Moody is free software under the GNU General Public License, version 3 or later (`LICENSE`).
What you send comes under the same licence, so make sure it is yours to send.
