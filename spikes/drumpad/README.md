# Trackpad drums spike

Throwaway. Can the Mac's trackpad program drums quickly? Where a finger lands picks the
drum, how hard it lands picks the loudness, and it can be played live into a loop or
written a sixteenth at a time (step input). It is a window of its own, not part of Moody:
nothing here touches the app.

    cd spikes/drumpad
    cargo run --release                  # the window, with sound
    cargo run --release -- --big-buffers # if the device refuses 128-frame buffers
    cargo run --release -- --mouse       # mouse clicks on the drawn pads play too
    cargo test                           # the sound, the loop, the MIDI file; and a look at
                                         # the window in target/tmp/look.png

The terminal prints a line per hit with the raw numbers it was made from. Those lines are
what tells which number tracks how hard a finger lands.

## What macOS gives (checked)

| What | Public? | How | Gives |
|---|---|---|---|
| Pressure | yes | `NSEvent` of type pressure | One value 0–1 and a stage (0 none, 1 click, 2 force click) for the whole trackpad, **only while it is physically pressed down**. A tap (tap-to-click) gives none. winit reads it (`WindowEvent::TouchpadPressure`), but egui-winit 0.37 drops it, so the spike reads the event itself. |
| Every finger's position | yes | `NSTouch.normalizedPosition`, from `NSEvent` touches, for a view with `allowedTouchTypes = .indirect` | 0–1 each way, an identity per finger, phase (began, moved, ended). Nothing about size or force. winit does not ask for touches on macOS, so the spike asks for them on winit's view and reads them in an `NSEvent` local monitor, as Moody's menu bar already reads keys. |
| Every finger's contact | **no** | The private `MultitouchSupport.framework` (`MTDeviceCreateList`, `MTRegisterContactFrameCallback`, `MTDeviceStart`), loaded at run time | Position, plus a size, a "pressure" field, a density and the ellipse's axes, per finger, about 100 frames a second, without a click and without the pointer over the window. The struct is reverse engineered (96 bytes, the layout every tool that reads it uses). |

So the coordinator's notes hold, with one correction: a finger's force is not in the private
framework either, as a calibrated number. What it has is how big the contact is, and how
that grows in the first milliseconds. Whether that tracks a hard hit is the main question.

## What to try

1. **Start it and put a finger down.** A white circle should follow it on the drawn
   trackpad, and the right panel should count "private framework" frames. If the circle
   moves up when your finger moves towards you, press F (flip).
2. **Play the eight pads with "contact size"** (the default). Tap softly, then hard. Does the
   loudness follow? Watch the "Fingers down" numbers and the terminal lines: which of size,
   pressure, density or major axis grows with a harder hit? Pick it in "Loudness from".
   The range learns from the last 32 hits; untick "learn" to set it by hand.
3. **"ms watched"** (default 12): how long a contact is watched before it sounds, taking the
   peak. 0 sounds on the first frame (fastest, the contact has barely spread); 20 hears
   the force better but late. Which feels playable?
4. **Switch to "2 AppKit (public)"** (key 2). Fingers turn orange. Loudness can then only
   be "fixed" or "click pressure": click the trackpad down on a pad; a deep force click
   is the loudest. Does clicking feel like a drum or like work?
5. **H holds the pointer still** so drumming does not move it out of the window. Esc, or
   leaving the window, lets go. Tap-to-click and two-finger scrolling still happen in place.
6. **Live:** R starts the loop (1 bar at 100 bpm, metronome on) and records into it, over
   and over (overdub). Q turns quantising off. C clears.
7. **Step input:** T. Touch a pad, or several at once for a chord (kick and hat): they go
   into the step under the cursor; lifting every finger moves on. Arrow keys move,
   Backspace clears a step. Space plays what you wrote.
8. **Cmd-S** saves the loop as `beat N.mid` in `~/Desktop/Trackpad drums/`, General MIDI
   drum notes on channel 10. Drop it on a Moody track to see it in the drum grid.

What would help most back: whether hits ever go missing or double, which number tracks
force (the terminal lines from a soft-then-hard run are perfect), what "ms watched" feels
right, and whether the 2 × 4 pads or the 3 columns is the better size of target.

## What we know will get in the way

- **System gestures still run.** Three and four fingers trigger Mission Control, app
  switching and so on, and two fingers scroll. Nothing an app does stops that (the private
  framework only listens). For drumming with several fingers, turn the gestures off in
  System Settings › Trackpad › More Gestures, or play with one or two fingers at a time.
- **Tap-to-click** makes clicks wherever the pointer is. Hold the pointer (H) over the
  drawn trackpad, where clicks do nothing. A click on the loop's grid shortly after a hit
  is ignored for the same reason.
- **The private framework is private.** It could change in any macOS release, and an app
  in the Mac App Store may not use it. Moody is not sold there, and tools such as
  BetterTouchTool have used it for years, but it is a risk to name. The public path
  (positions, loudness from clicks) is the fallback.
- **Only while the window is in front.** The private framework hears the trackpad
  everywhere, so the spike ignores it when the window is not focused.
- **Delay:** the sound comes at the next audio buffer (128 frames, under 3 ms), plus
  "ms watched", plus a frame of the trackpad (about 8 ms). The rig cannot measure the feel;
  your hands can.
- Not tried: the Magic Trackpad (it should appear as a second device; each is kept apart).

## If it works: into Moody

- The touch code (`src/mac.rs`, `src/touch.rs`) would sit beside `moody-ui`'s menu bar
  code, its frames going through `pointer.rs` like any other input, and every gesture a line
  in the table of gestures.
- The pads would be a mode of the drum editor: the drum map gives the pads' notes, and a
  hit goes in as a MIDI note in the record path (live) or at the editor's step cursor.
- Recording would use Moody's own transport and quantise, not this loop.
