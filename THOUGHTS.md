# Moody

I am considering building a DAW. I have used Cubase (and Logic) in the past and am now slowly getting into Reaper. Cubase was nice, but is a pain to update. Slow to start. Prone to crash (although it has gotten better over the years). Bloated with features that I don't use. Most problematic is that it would be very hard to get my other bandmates to use it since it is so expensive.
Reaper is what the rest of my band(s) are using, but pfffff. The interface and UX are pretty abhorrent. I have basically gone through all interaction settings and tried to make navigation throughout the app more like Cubase / Logic.

Some of the things I like from Reaper:
- Audio gets automatically routed through folder tracks (no more creation of separate group tracks like in Cubase / Logic)
- All actions are available in a big action list, and shortcuts can be assigned. Those can be dependent on context / view.
- Custom commands (or new actions) can be build/composed from all of those actions
- Through ReaScript, the whole DAW becomes scriptable (although I've not used it that much yet)
- Rendering presets, batch rendering. The UI for this could use some work though.
- There is a 'click' source item which is pretty interesting
- Searchable settings

Some of the things I don't like from Reaper:
- The (default) UX is horrible: zooming/panning/clicking/playing. I understand that it might be considered 'fast' when you get used to it, but for me it feels so alien.
- Recording and editing takes
- The auto-crossfade is a bit a hit/miss
- It stores the peak files usually directly in the same folder as the wav files. Sure, when sharing tracks through Cloud sync services will make sure you don't have to rerender those files, but it feels like clutter/noise
- It slices items sometimes where I didn't ask for it to be sliced. Especially with takes I think that happens.

Some of the things I like from Cubase:
- Recording and editing takes with the take lanes
- I like the tool selection with the numbers
- Navigation shortcuts (brackets for bar forward/backward, hold shift for jumping more bars)
- In the midi editor, by holding shift and double clicking a note event, you select all events for that same note within that media item from that note until the end of the media item. This allows for quickly moving whole groups of notes. Can be handy for editing midi drums for instance.
- Visuals for the audio media items are nice
- Freezing tracks (this is also possible in Reaper, but it seems that the track interface can't be adjusted to show a freeze button for quick freezing/unfreezing)
- Mixer view
- Vari audio: editing / time stretching from within the main editor window
- Finding transcients and then being able to quantize those transcients (with a percentage for instance and some other constraints/limits)
- Group editing of audio (for drum tracks for instance)
- There is this small slider that can be used to scale the audio display
- The editing experience is pretty great, actually also for automation
- I can configure which channels are visible, so I can for instance only show a guitar track and a drum track, so I can edit the timing of the guitar to the drums
- I think it is possible to duplicate a track without events / media items: that is really nice

Some of the things I like from Logic:
- The looks are pretty good overal
- Automation tracks: those work really well, activated / shown by pressing A.

Some of the things I don't like from Logic:
- What is up with those busses? 
- There was something funky going on in the mixer where you couldn't reorder busses or something
- No pre-roll for recording audio anymore
- Compared to Cubase where I could pick a tool with the numbers, it felt limiting to only pick two favorite tools: one for left click, one for right click.

Some of the things I like from Audacity 4:
- The theme looks great!
- Great choice of colors

Some of the things I would like for my DAW and would make it a success:
- Trackpad friendly
- Clean UI
- Quick to start

Some of the things I require from my DAW:
- Record punch-in/out based on selected region
- Audio record pre-roll (also for auto punched in parts)
- Tempo track
- Click track (customizable per bar for how many subdivisions), exportable
- Marker track(s) (integrated with batch render for rendering regions)
- Midi tracks
- VST support
- Being able to select/insert/drag/rearrange complete sections / ranges in the project
- Non-destructable audio editing
- Undo/redo
- Batch exporting of audio & midi, for stems and for complete renders
- Knowledge of the sample rate with which things were recording and being able to just resample on the fly to be able to playback on whatever the sample rate is for the current playback device. I've had quite some problems with Cubase (and sometimes even Reaper) where it would not be able to deal with an 44.1kHz project on a 48kHz audio device and would just play it back faster and thus higher pitched. Reaper does a better job of just doing what you would expect, but it also can be confused sometimes.
- Add a name to a midi CC track for instance
- Defaults have to make sense

Some of the things that would very nice to have:
- some basic VSTs such as EQ, compressor, limiter, reverb, spectrum analyzer integrated into the UI, like in Reaper and Cubase
- offscreen rendering of projects (if possible), so a kind of CLI
- MCP support for AI, for instance for aligning the timing (transcients) of a track to another track (mostly likely to the drums for instance)
- AI actions support
- multi-platform support
- command-pallete like in code editors, which can prefilter based on the current context (midi editer vs audio editor)
- being able to add comments/notes/conversations to items / timeline / ranges
- invert phase for channels
- switch easily between mono/stereo for channels but mostly for master channel (could also be a simple VST plugin though). Would be nice if you can mark it to be inactive when rendering/exporting audio.
- Render an item with FX to audio. For instance, to get reversed reverb as haunting swells.
- Would be cool if it was possible to 'comp' (part of) projects non-destructively. A little bit like in Adobe After FX I guess?
- Would also be cool to select a few split media items on a track, and then make the levels for each of those items so that the levels are a bit more alike. That would help a lot with (scratch) vocals recordings.
- Themable, hackable

My main use cases for the DAW:
- Recording ideas
- Writing songs
- Record and edit guitars / bass / vocals (sometimes drums or multiple inputs)
- Record and edit midi for synth parts
- Record and edit midi drums
- Mix/master songs
- Create click tracks for shows, together with midi (CC) automation for my guitar FX pedal
