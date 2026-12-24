# Panels, docks and windows

Builder details for the design page's `#lower` (Two panels, one dock, and tasks in windows of their own). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

15 · Panels, docks and windows

## Two panels, one dock, and tasks in windows of their own

Once six panels took turns in the zone under the timeline. This sorts them by what they are and lets each go where it is useful.

the first line and the two buttons in the status line: as built the mixer and the Editor in a window of their own, and the three tasks' windows: as built the click's bars in the Editor: as built 2026-12-01

### As built

| Panel       | Opens with                                                      | Is for                                                                                           |
|-------------|-----------------------------------------------------------------|--------------------------------------------------------------------------------------------------|
| Mixer       | ⌘1                                                              | [The mixer](mixer.md) and [Plug-ins](plugins.md).                                                    |
| Editor      | ⌘2, or a double click on a MIDI or audio item or a click region | The notes of one MIDI item ([Editor](editor.md)), an audio item's sound, or a click region's bars. |
| Render      | ⌘3                                                              | Files out ([Render, Click, Media](panels.md)).                                                     |
| Arrangement | ⌘4                                                              | The order the sections play in ([Arrangements](arrangements.md)).                                  |
| Media       | The palette, File › Media files                                 | The files the project uses ([Render, Click, Media](panels.md)).                                    |

- The mixer and the Editor share the zone, one at a time (the click's bars are a view of the Editor); the Arrangement, Render and Media files are tasks, each always in a window of its own (`Lower::task` in `panel.rs`). The status line starts with two buttons, *Mixer* and *Editor*, lit while their panel is shown: a press shows the panel, puts it in place of the other, or hides it. The others are reached by the keys, the menu bar and the palette.
- **The mixer and the Editor have a first line**, 20 points high, with no title. It is a bar: the zone's width on the panel's ground (`--panel`), ruled off by a line under it, as the mock's `.mxbar` and `.lhead` (as built 2026-11-26, `panel::draw_line_ground` in `crates/moody-ui/src/panel.rs`; before, the buttons stood on the zone's own ground and the line did not read as a bar). The bar is 30 high, as the mock's, from the zone's top edge to its rule, and the line's 18-point buttons stand in its middle, 6 points from either edge (`panel::line`, `panel::bar_bottom`); what is under it starts where it did. The rule between the strips that scroll and the master's stops at the bar. Only the mixer and the Editor draw it. The mixer's holds *Shown* and *Path* and, in Path, whose path it is. The Editor's says the item, its view and its buttons, or what to do when no MIDI item is selected. Both end in the button into a window of its own and have a cross that hides the panel: at the line's start on macOS, where windows have their close light, at its end elsewhere; a right click on the line does nothing. **A word in a group** (*Shown* and *Path*, the Editor's views, the click's sounds) keeps its own faint ground inside the group's, so the ones not chosen still read as buttons; as built (`kit::button::grouped` in `crates/moody-draw/src/kit/button.rs`, which draws as `kit::button::text`).
- A panel's key closes it again. The top 5 points of the zone are the resize grip: drag it, double click for the zone's own height (384: the 360 it had, and the line), Esc undoes the drag. The timeline keeps 300 points, unless the window is too short for the zone's least height as well.
- Small buttons are one widget, 18 points high and accent when on, in the status line and in every panel but Media files, whose two buttons are as high but have a third, greyed state of their own.
- **The mixer has a monitor strip** right of the master: Dim, Mono, Swap and Mute, and monitor fx. It changes what you hear and never what is rendered.
- A slot whose plug-in is missing is marked on its strip; the project still opens and plays without it.

### Proposed: what goes where

Try *Layout: Two screens* above. The six are not the same kind of thing. A **panel** is something you work in while the song plays. A **task** is something you open, finish and close. Sorting them that way leaves the lower zone with two tenants.

| Thing            | Kind                 | Lives                                                            | Opens with                                                             |
|------------------|----------------------|------------------------------------------------------------------|------------------------------------------------------------------------|
| Mixer            | Panel                | The lower dock, or a window of its own                           | ⌘1                                                                     |
| Editor           | Panel                | The lower dock, or a window of its own                           | ⌘2, a double click on a MIDI item or a click region                    |
| Arrangement      | Task                 | A window of its own, always                                      | ⌘4, the Song menu, the palette, the chip in the top bar                |
| Render           | Task                 | A window of its own, always                                      | ⌘3                                                                     |
| Properties       | Task                 | A window of its own, always ([Info](info.md))                      | An item's menu, ⌘I, the palette                                        |
| Comments         | Task                 | A window of its own, always ([Comments](comments.md))              | ⌘5, the palette, the piece in the status line                          |
| Media files      | Task                 | A window of its own, always                                      | File › Media files, the palette, the offline notice in the status line |
| History          | Task                 | A window of its own, always ([Undo history](history.md); as built) | ⌥⌘Z, the Edit menu, the palette, the status line's undo list           |
| The click's bars | A view of the Editor | Wherever the Editor is                                           | The click's menu, a double click on a click region                     |
| Settings         | Task                 | Over the main window, as built                                   | ⌘,                                                                     |

- **The Arrangement is a window.** Putting sections in order is something you open, do and close: it is a task, as Render is. It has no button in the main window: a button in the status line sits under the lower zone and promises to fill it, and the Arrangement never does. It opens from the Song menu, the palette and ⌘4. Being a window, it can stand beside the main one, level with the Sections lane it talks about, while the mixer or the Editor stays open below.
- **Render and Media files are windows.** Nothing in them follows the playhead, and neither is wanted while playing or editing. They are real windows, not sheets over the main one: a render can run in its window while work goes on. What they have to say when closed stays in the status line (*Rendering 2 of 5*, *X is offline*), and a click there opens the window.
- **The click's bars are edited in the Editor** (as built 2026-12-01; before, they were a Click panel of the lower zone). Bars across, levels up: it is a grid like the drum grid. The Editor shows what is selected: a MIDI item's notes or a click region's bars. The first line says the region's name and bars, then its sound and its split of a beat, and ends with the window button and the cross as for a MIDI item. An audio item's sound and gain line are there too ([Audio in the Editor](audio.md); the Waveform view as built).

### Proposed: the first line of every panel

- **It has no title and no switch.** The mixer and the Editor cannot be mistaken for each other, so a name in the line says nothing, and the two buttons at the left end of the status line switch the dock. Earlier versions had the two names as buttons, then one as a plain title. A panel in a window of its own is named by the window's title bar.
- **It holds the panel's own things:** what it is showing, and its buttons. A panel with nothing to show says what to do, in that line (*Select a MIDI item to edit its notes, or double-click one*).
- **It ends with two buttons:** *into a window of its own*, and *close*.
- **Small buttons are one widget at one height,** 18 points, accent when on, in every panel and window.
- A right click on the line lists the two panels, ticked where shown, and offers the window.

### Proposed: a panel in a window of its own

- **Either panel can leave the main window:** by the button at the end of its line, by dragging the line out of the main window, or from the palette (*Mixer in a window of its own*). It is then an ordinary window: it can go to another screen, be resized, and go full screen there.
- **It is the same panel.** The same first line, with *back into the main window* where the window button was. Closing the window hides the panel; it does not put it back.
- **A panel's key shows and hides it wherever it lives.** So do the two buttons at the left end of the status line, which are lit while their panel is shown and carry a dot while it lives in a window. A click on the button of the panel that is not docked puts it in the dock in place of the other, and does not close the dock. For a panel in a window the button shows the window and brings it forward, or hides it.
- **When the shown panel leaves the lower dock,** the dock shows the other one. That is the point of it: the mixer on the second screen and the Editor under the timeline, both in sight.
- **There is no "lift the whole zone".** With two panels to a dock, lifting both is lifting the zone, and they then get a window each, which is what a second screen wants.
- **A window's size is its own.** A tall mixer window has long faders; a tall Editor shows more octaves.
- **Keys work from every window.** Space, R, undo and ⌘K act on the project whichever Moody window is in front. The palette, Settings and About open over the main window and bring it forward.
- **Where each panel lives is remembered,** with each window's place and size, with the rest of the view on this computer, and in a layout ([The model](model.md)). A window whose screen is gone comes back docked.
- **Plug-in windows** stay as [Plug-ins](plugins.md) has them. A panel's window is not always on top; a plug-in's is.

**Decided here**

- **There is one dock, below.** An earlier version of this section had a side dock for the Arrangement and a third button for it in the status line. Both are gone: the button sat under the lower zone and opened something elsewhere, and a dock with one tenant that is a task is a window.
- **The Arrangement, Render and Media files do not dock at all.** If a render's settings are wanted beside the timeline, that is a window beside the main one.
- **Two buttons in the status line, where this section first had six.** They are the one place in the main window that says which panels exist and where each is.
- **Building it:** egui draws further windows as viewports of the one app, so a panel is the same drawing code handed another rect. The test rig then needs a way to name the window a pointer is in.
- In the mock a window of its own is drawn over the main window and dragged by its title bar. It stands for a window anywhere; it cannot be resized here, and the line cannot be dragged out.

**In the code** (`crates/moody-ui/src/`)

- `panel.rs`: `LOWER_H` 384, `GRIP_H` 5, `KEEP_TIMELINE` 300, `BUTTON_H` 18 and `small_button`, `LINE_H` 20 with `line`, `App::line_of` (`LineParts`: the panel's own things, the window button, the cross) and `press_line_buttons`. `panelwindow.rs`: a panel in a window of its own (`Outs`, where each lives; a pointer per window; the keys handed to the main window), `MIN_W` 480; `viewfile.rs`, `PanelWindow`: what is kept. `tests/it/rig/windows.rs`: the rig's second windows. `mixer/mod.rs`: `MIN_LOWER_H`, `ABOVE` (the line over the strips); `mixer/layout.rs`: the line's rects. `editor/mod.rs`: `HEAD_H`, the line's. `arrpanel.rs`: `TOP_H` 18. `app.rs`, `status_line`: the two buttons.

**To build**, each step useful alone

- **Built:** one small-button widget, 18 high, used by every panel's line.
- **Built** (`window::mixer::the_mixers_line…`): the first line of the mixer and of the Editor, and the two buttons in the status line. The line ends with the button into a window of its own (back into the main window, in that window) and the cross; the status line's button of a panel that lives in a window has a dot. **Still to build** in the line: the right click that lists the two panels. The status line's buttons carry their names, not icons.
- **Built** 2026-11-27 (`window::tasks`): the Arrangement, Render and Media files each a window of its own (`Lower::task`), never in the lower zone, which keeps what it showed. The Arrangement is drawn as a column: the tabs, what plays, the sections, the five buttons at the foot. Their keys and actions (⌘3, ⌘4, File › Media files) show and hide the window, and the window's close button closes it. A render started elsewhere and a relink or collect bring their window forward. Closed, the status line says *Rendering 2 of 5* or *2 offline*, and a click there opens the window (`STATUS_TASK`); offline files no longer open Media files by themselves. Where the system gives no second window (and in the rig, unless `rig.own_windows()`), a task's window is drawn inside the main one, over the timeline, with a title line and a cross (`panelwindow.rs`, `tasks_inside`; `rig.task_window("Render")`). First sizes: Render 1300 × 440, Media files 820 × 440, the Arrangement 380 × 520.
- **Built** 2026-12-01 (`click::a_double_click_on_a_click_region_opens_its_bars_in_the_editor_until_another_item_is_selected`, `window::topbar::the_click_button_turns_the_click_on_and_its_right_click_offers_its_bars`): the click's bars as a view of the Editor (`Target::Click` in `editor/mod.rs`, drawn by `clickedit.rs`). `click.panel` opens the Editor on the selected click region, else the one under the playhead on the click track, and hides it when it shows them; with no click it says so. `Lower::Click` is gone; a view file that named it shows the Editor.
- **Built** (`window::panels`): a panel in a window of its own, `view.undock_panel` and `view.dock_panel`. It is the same panel with a pointer of its own and no top edge to drag; its key, the status line's button, the cross and the window's close button show and hide the window; the zone shows the other panel when the one shown leaves; keys typed in the window are the app's; a menu opened there is drawn there; where each lives, with place and size, is kept with the view. The rig names the window the pointer is in (`rig.enter("Mixer")`).
- **Built** 2026-12-22 (`window::place`, `windowplace.rs`; Beer: once for the whole app): the main window opens where it was, in `window.json` beside `settings.json`: its place and size when neither maximised nor in full screen, and those two. The other windows stay with the project's view, a pedal board's own window now among them. A window is only put back where a screen shows at least 100 × 14 points of its top; otherwise the main window opens in the middle of the first screen, a plug-in's editor in the middle, and a panel's or a board's where the system says, no bigger than the biggest screen. On Wayland an app cannot place its windows: size, maximised and full screen come back there, the place once winit has `xdg-session-management` (rust-windowing/winit#4636).
- **Built** 2026-12-23 (`window::panels::where_the_close_light_is_on_the_left…`; Beer): on macOS every cross that closes a panel or a window inside the main one is at the left, before what its line says: the mixer's and the Editor's line, an fx's window and the fx column ([Plug-ins](plugins.md)), a conversation ([Comments](comments.md)) and a task's window drawn inside the main one. `App::closes_left` says so, by whether the window draws its own title bar (`Options::title_bar`). A window of its own has the system's close light and no cross. Crosses that remove a line from a list stay at its end. Windows and Linux are as they were.
- **Where it differs, still to build:** the line cannot be dragged out of the main window. The palette has one line, *Panel in a window of its own*, that asks which, and *Panel back into the main window*. A window whose screen is gone is opened where the system puts it, not docked (below). A built-in's window opened from the mixer's window appears in the main one. A menu taller than the panel's window is cut by it: the mixer's window starts 600 points high for that. The palette and the settings bringing the main window forward is written and not tested.
