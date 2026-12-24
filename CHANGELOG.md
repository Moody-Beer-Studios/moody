# What's changed

Each release of Moody, newest first. Moody shows the part since your last version after an
update.

## 0.1.0-alpha.6

The Piano sounds a lot more like a real grand, the knobs of your MIDI controller can play any
effect, and every effect's window is easier to use.

One thing to know before you update: a song you save in this version no longer opens in alpha.5 or
older. If you share songs with someone, update together.

### New

- A second version of the Piano. Every key takes its tone from measurements of a recorded grand:
  how each overtone starts and fades, the knock of the body, and how a key answers your touch. Songs
  you made with the first version keep it. To change one over, click the version button in the
  Piano's window.
- Any value of an effect or instrument that comes with Moody can be played by a knob or pad. Press
  the MIDI button in its window, then a value, and turn a knob. Knobs that turn without end work
  too.
- Your controller has a window of its own (View › MIDI controller). Touch each knob and pad once and
  Moody draws it. It shows what everything plays, and you can turn and press it on the screen.
- Notes to MIDI… in an audio item's right-click menu writes down what was played or sung, as a MIDI
  item on a new track. It works for a single line and for chords; expect to fix a few notes in chords.
- Right-click a fade to pick its shape from a list. Rest on a shape to see it on the item first. A
  dot on the curve bends it, and a crossfade has one too.

### Better

- The windows of the effects show only the rows that do something, the ones you need most first. A
  choice opens a list where you hear each one before you pick it, and a time and its note share a row.
- The EQ shows the band you hold, and you choose its type at its dot. The Compressor, Gate, Octaver
  and Wah can be dragged in their pictures.
- The Distortion and the Fuzz have a Clean knob that mixes in the sound of your guitar as it came in.
- Bypass looks the same everywhere: a green circle when an effect works, a yellow ring when it is
  bypassed. Add fx searches right in the list.
- On a Mac the crosses that close panels are at the left, as on every other window.
- A new fade is a straight line. The fades you already have stay as they are.
- The docs have a page on every effect and instrument, with sounds, and most effects can be tried
  right on the page.

### Fixed

- A double click on a fade no longer opens the Editor as well.
- Set fade in… and Set fade out… start from the length the fade has.
- A long track name no longer cuts off the effect's name in its window.
- On Windows, searching everywhere for missing files now looks in your home folder too, and a path
  that starts with ~/ works. Thanks to SeeDoubleYou for this one.

## 0.1.0-alpha.5

On a Mac, install this version by hand: download it, quit Moody and drag it to Applications over
the old one. Updates after this one install by themselves.

This version shows whether an input is really there before you record, and the layout of
the audio settings is improved.

### New

- An armed track whose input isn't there shows it: its R is struck through and the status line says
  what is missing. Click the input to choose another, or a connected device that does have it. Plug
  the device back in and the track is ready again.
- Settings › Audio has a level meter for every input and output, and a test sound. Under the buffer
  sizes it says how long it takes from playing to hearing it, how hard your computer works, and
  whether the sound dropped out.
- Moody opens its window where you left it, at the same size. On Linux with Wayland the desktop
  decides the place.

### Better

- The line under the track headers that counted hidden tracks is gone, so the tracks get its room.
  The track list (⌃T) still shows what is hidden. The status line only speaks up when a hidden track
  is soloed or armed, or when the monitor is muted while its row is hidden.

### Fixed

- Restart now installs the update on a Mac and starts Moody again. It used to quit and leave the
  old version in place. If an update can't be installed, Moody now says why.
- When the input device you chose is unplugged, Moody no longer records from another one in its
  place. It opens yours again once it is back.
- “Edit the click per bar” works before you have ever turned the click on.
- Scrolling and clicking in What's changed no longer reaches the list of projects behind it.

## 0.1.0-alpha.4

Moody picks the way of stretching that suits a recording, and your songs keep the sound they were
made with. Moody is also made in the open now: all of its code and history is on GitHub, and pull
requests are welcome.

One thing to know before you update: a song you save in this version no longer opens in alpha.3 or
older. If you share songs with someone, update together.

### New

- Moody listens to a recording and stretches it as a voice, as held chords or as any other sound.
  Choose one yourself under Stretch in the item's menu and that is what it uses. Items you
  stretched before stay as they were.
- A song remembers which version of every built-in effect, instrument and of the stretching it was
  made with. When one of them gets a better sound in a later Moody, your song keeps the old one
  until you choose the new one.

### Fixed

- Recording on a track whose input your audio device doesn't have now stops you right away and says
  why. It used to look like it was recording, while nothing was written.
- A recording started while a loop plays is no longer lost when you stop just after the loop goes
  round.

## 0.1.0-alpha.3

Stretching sounds better, rendering can do more, and REAPER projects open from inside Moody.

One thing to know before you update: anything you stretched or transposed in the first alpha
may sound a little different, because the stretching itself changed. (There is no alpha.2: a fix
came in just before it went out.)

### New

- An item can be stretched as a voice or as held chords. Right-click it and look under Stretch.
- Rendering stems without their effects, and normalizing to a peak or a loudness. Each file draws
  its waveform while it renders and marks where it clipped.
- Open… takes a REAPER project (.rpp) and makes a Moody project beside it. Dropping one on the
  window works too.
- The click can have its own pitch on every beat, set in the click's bars.
- The master's and the monitor's rows can be resized and hidden, each on its own.
- A command in the palette that types one value for all selected automation points.

### Better

- Stretching keeps the attack of each hit, and low notes stay steady.
- A new idea starts with one armed track, so you can record right away.
- The timeline scrolls along when you drag a track near its top or bottom.
- The ruler marks its bars and beats, and the numbers no longer sit on the range.
- The tooltip of a track's lanes button shows its key, T.

### Fixed

- On a Mac, recordings land where you played them, also when you never measured the round-trip
  latency. With a MacBook's own microphone they used to land almost 30 ms late. Recorded MIDI
  shifts by a few milliseconds too. What you already recorded stays where it is.
- An audio file outside the project's folder that another program changes while Moody plays it
  can no longer crash Moody.
- A file louder than +20 LUFS no longer measures as silent.

## 0.1.0-alpha.1

The first version anyone besides me gets to try. It is an alpha: expect some rough edges. I
would appreciate it if you let me know of any you encounter!

What is in it:

- Recording audio and MIDI, with pre-roll, punch in and out, and takes in lanes to comp from.
- Editing items: fades, splits, stretching, transients, and quantising audio to the grid.
- A MIDI editor with a piano roll and a drum grid, and playing notes and drums on the trackpad.
- Folder tracks, sends, freezing, automation, and a track header that does the mixer's work.
- Built-in effects (EQ, compressor, reverbs, delays, guitar pedals, an amp with .nam captures,
  cabinets, a pedal board) and instruments (a modelled piano, a sampler, a drum machine).
- VST3 and CLAP plug-ins, each in a process of its own so one that crashes does not take Moody
  with it.
- Opening REAPER projects, and bringing your REAPER keys along.
- Rendering to WAV and MP3, whole songs or stems.
- A palette for every action, typing to filter any menu, and project templates.
- Logs, and crash reports you can look at and send, or not. Nothing leaves your computer
  unless you press Send.
