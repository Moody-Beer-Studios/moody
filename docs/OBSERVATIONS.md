# Observations

This file describes observations made by a human. Whenever something is addressed by implementation/documentation or folded into the specs and requirements, then it can be removed from this document.

## Scrolling

When scrolling back with `[`, the window jumps just enough to keep the playhead in view. However, I would like this to be more in line with what I'm used from Cubase: jump a whole page back so that the playhead ends up on the right side of the screen. This reduces jumps in the full window, and is therefore easier on the eyes for humans.

I could also foresee having an option to make the whole viewport scroll smootly while the playhead stays near the edge of the viewport. So the content scrolls but not the playhead, at the moment where it would have jumped instead. Whether this works nicely is highly dependent on the UI being capable of animating smoothly.


## Audio Device Configuration

I think it should be possible to configure audio devices. And I want the application to be 'smart' about it and remember all the settings per selected device configuration. Just like the app will now store the latency measurement offset for a specific device combination so that recordings can be placed perfectly.


## Recording

When multiple tracks / inputs are recorded at the same time, then it would be nice to have them automatically grouped, so that edits would apply to them all. Or at least it should be possible to configure such a thing in the settings to toggle this. Should be on by default.


## Splitting Items

Currently, when splitting items, both parts stay selected, but I think only the latter part should be in selected state.


## Selecting Items

We need to have support for selecting items by clicking and dragging. I noticed that multiple items can be selected by holding shift and clicking items, but I expected actually ⌘ to do that, like in Finder.


## Interactions and key mapping

I think (like in Reaper) we need to be able to remap all keys and interactions. And be able to invert certain directions. So for instance: I like ⌘+scroll (down?) to zoom in, but others might want to have this reversed. And they might want to have it just on scroll with no modifier. Or use another modifier key.


## Fade in/out types

Would be great to be able to adjust the fade in/out types for media items. I think currently some linear fade is used, but I would love for a logarithmic one to be the default so that the fade is more perceptually linear.
For cross-fades however, I would rather have a fade that keeps the power for both items approximately the same.


## Fade in/out tool

There needs to be a visualization of the applied fade on media items.


## Metering

Each track should have an output metering indicator of some sort. And also for input (when armed for recording). Could be as simple as a vertical line.


## Markers

Markers when they overlap with regions are hidden and the interaction is not clear.


## Tempo track

I don't know how to add time signature changes with the mouse. I did manage to do it through the command palette. In Reaper, tempo and time signature changes are both done together and each event in the tempo track can hold either a tempo change, or a signature change or a combination. And it has this setting to state whether the tempo gradually moves to the next tempo marker or whether it stays constant. Not sure yet how to adjust such things here.


## Key bindings

We need a proper UI for managing this, because it needs to show a list of all (user) actions / commands with a way to set the key bindings. This can also serve as an overview for how things work.


## Command Palette

Would be cool to show a little doc string + a link to a manual about how this feature works, what it does, how to trigger it from the UI, etc.
