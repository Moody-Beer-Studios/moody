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
Ubuntu). `cargo run --release` builds and starts Moody.

Before you send a change, run:

```sh
tools/check.sh
```

It runs what every commit has to pass: `cargo fmt --all --check`, `cargo deny check licenses
sources`, `cargo test --workspace` and `cargo clippy --workspace --all-targets`, and prints only
what failed. `tools/check.sh --quick moody-ui` checks one crate. The same check runs on your
pull request, on Linux and Windows.

A few things that keep the code the way it is:

- No new dependencies without asking first. Ones that are taken are listed once, with the
  reason, in the root `Cargo.toml`, and must not be copyleft (see `deny.toml`).
- Window changes come with a window test (`crates/moody-ui/tests/it`), engine changes with an
  engine test. Tests never open a real audio device.
- British spelling, terse comments that say why, test names that are sentences.
- `rustfmt.toml` sets the line width to 130.

Your pull request should start from the latest `main`. It gets merged by squashing, so its
commits don't need to be tidy. You don't need to update `CHANGELOG.md`; I do that when I
release.

## How your change gets in

Moody is worked on in a private repository, and each release lands here as a single commit.
When I take your pull request, it goes into that repository with you as its author, and this
pull request is marked merged. It ships with the next release.

## Licence

Moody is free software under the GNU General Public License, version 3 or later (`LICENSE`).
By sending a pull request you agree that:

1. the change is your own work, or you have the right to send it under these terms;
2. it is licensed to everyone under the GPL-3.0-or-later, like the rest of Moody; and
3. you also license it to me, the maintainer of Moody, under the MIT licence, so that I keep
   the freedom to license Moody under other terms later.

The pull request form has a box for this. If you'd rather not agree to the third point, say
so in the pull request and we'll find another way.
