# M0 feel spike

Throwaway. Answers one question: does an egui + wgpu timeline feel right under a trackpad,
and does it meet budgets B-1 (start-up) and B-3 (frame cost) from `docs/SPEC.md`?

    cargo run --release                 # interactive
    MOODY_BENCH=1 cargo run --release   # scripted camera, prints timings, exits

100 tracks × 20 items with synthetic waveforms. No audio.

| Try | How |
|---|---|
| Pan | two-finger scroll, or middle-button drag |
| Zoom time, anchored at pointer | pinch, or ⌘ + scroll (up = out) |
| Zoom track height | ⌥ + pinch; keeps the selected item's track in place when it is on screen |
| Waveform display scale | ⌥⇧ + scroll |
| Tools | `1`–`9`; hold a number to borrow that tool and return on release |
| Smart zones (Select tool) | hover an item: edges trim, top corners fade, top centre gain, body move; ⌃-drag body slips; ⌘ suspends snap; snap grid follows zoom (shown in the top bar) |
| Split | `3`, click an item |
| Playhead | click ruler or empty lane (snaps to the grid; ⌘-click places exactly); `Space` plays; `[` `]` by bar, with ⇧ by 4; hold ⌘`[` / ⌘`]` to glide, add ⇧ to glide fast |
| Zoom from keys | ⌘`=` / ⌘`-` zoom time (around the playhead when visible); ⌥⌘`=` / ⌥⌘`-` zoom track height |
| Follow | during playback the view pages when the playhead nears the right edge; scrolling it off screen stops following, bringing it back resumes |
| Limits | cannot zoom out past the project filling 70% of the view, nor scroll more than 30% past the content |
