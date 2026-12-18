# Moody

Moody is a DAW I am making for myself: for recording ideas, writing songs with my bands, and
recording and editing guitar, bass, vocals and MIDI.

I came to it from Cubase and Logic, and then REAPER, which my bands use. Each does things I
love and things that get in my way. Cubase is lovely to edit in, but slow to start and
expensive to ask bandmates to buy. REAPER does nearly everything, but I spent weeks turning
its settings until clicking, zooming and recording felt like something I knew. So I started
on the DAW I actually wanted to use: quick to start, clean to look at, made for a trackpad,
with defaults that make sense.

It is an alpha. I use it every day, and it will still surprise you now and then. Keep a copy
of anything you care about.

![Moody's window: a small song with drums, guitars with takes, bass, vocals and keys](site/img/window.png)

There is more about it on [moody-beer-studios.github.io](https://moody-beer-studios.github.io/),
and [the docs](https://moody-beer-studios.github.io/docs/) show how to record, edit and mix in it.

## What it does

- Records audio and MIDI, with pre-roll, punch in and out, and takes in lanes to comp from.
- Edits items with fades, stretching and transients, and quantises audio to the grid.
- A piano roll and a drum grid, and notes and drums played on the trackpad.
- Folder tracks that sum their children, sends, freezing and automation.
- Built-in effects (EQ, compressor, reverbs, delays, guitar pedals, an amp that loads .nam
  captures, cabinets, a pedal board) and instruments (a modelled piano, a sampler, a drum
  machine).
- Hosts VST3 and CLAP plug-ins, each in its own process, so a crashing plug-in leaves Moody
  running.
- Opens REAPER projects and takes your REAPER keys along.
- Renders to WAV and MP3, whole songs or stems.

[CHANGELOG.md](CHANGELOG.md) says what changed in each version.

## Getting it

Download the latest version from [Releases](../../releases). Once it runs, Moody keeps itself
up to date.

| System | Download | First start |
|---|---|---|
| macOS 11 or newer | `Moody-…-macos-universal.dmg` | Open it and drag Moody to Applications. |
| Windows 10 or newer | `Moody-…-windows-x64-setup.exe` | Windows warns about a new app: More info, then Run anyway. |
| Ubuntu, Debian | `moody_…_amd64.deb` (or `arm64`) | `sudo apt install ./moody_…_amd64.deb` |
| Other Linux | `moody-…-linux-x86_64.tar.gz` (or `aarch64`) | `tar -xzf moody-….tar.gz --strip-components=1 -C ~/.local` |

On Linux Moody needs ALSA (or PipeWire's ALSA support) and a desktop with Vulkan or OpenGL.
I use the Mac version myself. The Windows and Linux ones are built and tested the same way,
but get less of my time.

## Building it yourself

You need the latest stable Rust, and on Linux the ALSA headers (`libasound2-dev` on Debian
and Ubuntu).

```sh
cargo run --release
```

`docs/` has how Moody is meant to behave ([DESIGN](docs/DESIGN.md)), what it must do
([SPEC](docs/SPEC.md)), how it is built ([ARCHITECTURE](docs/ARCHITECTURE.md)) and what comes
next ([ROADMAP](docs/ROADMAP.md)).

## Telling me about problems

Please open an [issue](../../issues) when something is wrong or when you have an idea. When
Moody crashes, it offers to send a report at the next start; Help → Send feedback sends one
any time.

I'm not taking pull requests for now. Moody moves fast and I'd rather hear what you need than
merge code I then have to rework. That may change later.

## Privacy

Moody sends nothing unless you ask it to. A crash report or feedback goes out only when you
press Send, and the window shows you what is in it first. The update check asks GitHub
whether there is a new version, and nothing else.

## Licence

Moody is free software under the [GNU General Public License, version 3 or later](LICENSE).
The parts it is built from, and their licences, are listed in About Moody.
