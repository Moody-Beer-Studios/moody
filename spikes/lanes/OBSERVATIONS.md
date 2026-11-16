# Spike Lanes

I quite like this! Seems fairly simple.

The only thing I might not like is that it the lanes view immediately shows up, even when it is just the first take. I would rather it only opened if the recording added a lane.

I liked from the 'views' spike that I could double click a take to open up the lanes. But on the other hand, I also know that in the full app, double-clicking should probably open up the audio editor.

I think a muted take (if it is the only lane) should also draw in the main track, so that there is an indication that there is some take underneath there that could be activated. 
I also know that Cubase draws slanted lines on the main track to show that there are multiple overlapping items on the underlying take lanes. Something similar to that might also help with the visualization.

Does flatten render a new track? It was so fast... Ah, now I see it: I flattened it without having the lanes open. Looks perfect. I understand that it takes the choosen takes, renders it, removes the choosen lanes and keeps the unselected takes. I think it makes sense. And then especially with the 'Clean up' feature!

I do really like the cross-fading feature.

What is missing, is a way to drag a take from a lane onto another track. That is not even possible if you just have one lane, 


Not really sure what happens here, and how I got it to be in that way, right after the playhead:
![what is going on](image-20261116-220750.png)

But it was quick to solve though.

I think I actually like it very much that I don't have to deal with the concept of a comp! I think we can ditch the 'Group' and 'Ungroup' features: they don't really add anything extra, on top of Flatten and Clean up!

One thing I did expect was when I have multiple items selected, and I increase the level, all the selected items should increase their level.

I'm also not sure that when I double click a take, that if that take has adjacent parts already active, that it automatically glues it... Maybe that should be reserved for a double click on an already active take. Then a user could double click twice on an inactive take to first make it active, and then glue it to adjacent takes (if they were already active).


---

## How these were addressed (Claude, 2026-11-16)

- **The lanes open on the first take.** They no longer do. A track shows its lanes when
  a recording leaves it with a second lane. When the spike opens, only tracks with more
  than one lane show theirs.
- **Double-click to open the lanes.** A double-click on the track's row shows or hides the
  lanes, as one on the header already did. In the app that double-click probably belongs to
  the audio editor, so this is for trying here, not a decision.
- **A muted take should show on the main track.** Where nothing plays, the row now draws
  what lies beneath, dim, in its lane's colour and with its name. It can be clicked and
  selected there, and `M` makes it play again. This holds for every lane, not only when
  there is one.
- **Cubase's slanted lines.** The strip above the row has slanted lines wherever the
  lanes hold more than one piece: there is something to choose there. The overlap of a
  crossfade does not count. They show with the lanes open and closed.
- **Flatten, clean up, crossfades.** Unchanged.
- **Dragging a take onto another track.** A piece, or the selection, dragged onto another
  track's row or lanes moves there. Alt-drag copies it there. It lands as a recording would:
  on the first free lane, playing where it played and displacing what played there. The
  track it left has silence there, with the dim piece beneath showing on the row. Dragging
  between the lanes of one track is still not built.
- **The picture.** Found and fixed. A double-click (or `M`) on a piece next to a
  crossfade made the chosen piece play, but also cut its lane-mate. The neighbour reaches a
  little past the cut there, and that sliver was cut off and made to play too. The result
  was one piece playing inside another, and the outer one then fell silent after it. That
  is the narrow "Take 1" beside the X in the picture. Choosing a piece now makes exactly
  that piece play and cuts nothing on its own lane (`Track::choose`). A swipe also leaves
  the sides of crossfades at its ends alone. `a_choice_beside_a_crossfade_leaves_no_piece_playing_inside_another`
  reproduces the picture and checks 200 random sessions. **Not fixed:** a split inside a
  crossfade (`S` at a playhead there), moving a cut, or a crossfade longer than a quarter
  of a second can still leave one piece playing inside another. Fixing that needs
  `spans()` (what plays) to handle such a pile, rather than every edit avoiding it.
- **Groups.** Gone, with `G`, `U`, the strips and the Range tool, which only made groups.
  The Comp tool is now `3`. A stretch on every lane is selected with the rubber band: from
  the strip above the row (or empty lane space), down over the lanes. `S` with nothing
  selected first cuts every lane at the playhead, for an exact edge. G3 and V5 now copy and
  flatten that way.
- **The level of several selected items.** A level drag changes every selected piece by
  as many decibels.
- **A double-click glued.** It no longer does. A double-click on a piece that does not play
  makes it play, as itself. A double-click on a piece that plays glues it to the pieces
  beside it on its lane that play and carry on from it. G2 step 3 now takes two
  double-clicks to bring the long take back in one piece. A swipe with the Comp tool
  still glues what it leaves without meaning, as before.


---

Starting to look really promising!

One thing that I'm considering, while I asked you to start working on this, is how colors are defined here. In the current app, colors are defined per track. In this spike, the colors are defined per lane. And chosen automatically when a take lane is added.

I have to think about this a bit. I am really used to having the colors per track (for instance, red for drums, orange for bass, yellow for guitars, blue for vocals, purple for synths), but I liked having the colors per lane, because that gives an extra way for your brain to have an idea of which take is which. 
Maybe we could have both: when the take lanes are expanded, then it is colored with the take lanes, and when folded, colored with the track color.

One thing I noticed: when dragging an item to another track: if the lane is empty, then it should 'autocollapse'.

You've chosen to use the bar above the audio display to show the slanted stripes, but I'd rather not use that space for it, but paint behind the audio item, behind the wave form itself. Then the media items can take up the full height of a track.

---

## How these were addressed (Claude, 2026-11-16, second round)

- **Colours per track or per lane: both.** A track has a colour of its own (`Track.colour`):
  yellow for the guitar, blue for the vocal, a violet-blue for its double. It shows down
  the edge of the track's header. While the lanes are folded, what plays on the row is in
  the track's colour, and so is what lies dim where nothing plays. While they are open, the
  row and the lanes take each lane's colour, as before, to tell the takes apart. The
  colours are fixed in `demo.rs`; there is no way to change them in the window.
- **A lane left empty collapses.** When pieces are dragged to another track, the lanes they
  leave empty go and the others are numbered again. A track left with one lane folds. This
  happens when the drag is let go, not during it, so that the rows do not shift under the
  pointer. A delete does the same. Undo brings the lane back but leaves the track folded:
  being folded is not part of the project.
- **The slanted lines behind the waveform, and items at the track's full height.** The
  strip above the row is gone (with the groups, it had nothing else to show). Items on the
  row now fill the track's height, and the slanted lines are drawn on the piece's
  background, behind the waveform, fainter than before. A rubber band over every lane now
  starts on empty space on a lane or on the row; G3 and V5 start it on the last lane.
