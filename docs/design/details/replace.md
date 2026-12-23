# Replace an fx where it stands

Proposed on the design page, `#replace` (2026-12-17, after Beer found there is no way to replace an existing fx
directly: today it takes *Add fx*, a drag up the chain and the old one's cross). Mock part
`window-layout/mock/34-replace.js`, demos `replacemenu`, `replacechoose`, `replacewin` and `replaceinst`.

## What it is

- **In the track controls' fx list** (the header of `docs/design/track-controls`, the Proposal): a line under the
  pointer shows *replace* (11 px, faint, the accent under the pointer) before its cross. A click turns the line into
  the list's search field in its place (`.tsearch`, placeholder *Replace EQ with…*), its results under it indented
  with a rule, the one in place marked *in its place now* and not chosen; Enter or a click on a result replaces it,
  Esc puts the line back, *+ Add fx* hides meanwhile. No note follows (Beer, 2026-12-17: it need not show). A right click on a line opens its menu: *Open its window*, *Replace…* (the same field),
  *Bypass*/*Turn on*, *Remove*. The design page shows it in `window-layout/replace-in-controls.html` (a copy of the
  track-controls page with this added; `#search` and `#menu` open those states), framed on the card.
- *Replace…* in every fx's right-click menu, after *Open its window*: the header's fx list, the inspector, a mixer
  strip's slot, the master's and the monitor's chains (all share the menu `FX` in `context.rs`). An instrument's
  line says *Replace instrument…*. A pedal board's menu (`BOARD`) has it too.
- The name in an fx window's bar (a built-in's window and the host bar over a plug-in's editor) is a button with a
  small down arrow. A click opens a list hanging from the bar (230 wide in the mock): a search field (*Replace
  Compressor with…*) and up to eight results, the one in place marked; ↑↓, Enter or a click replaces, Esc or a press
  beside it closes it. The window stays and shows the new fx. For a plug-in's own editor (VST/AU, a window of the
  system in a helper process, `window/mac.rs`), the list is Moody's, laid over the editor under the host bar like the
  bar itself; on a choice the editor closes and the new fx's window opens with the same top-left (a built-in's
  window, or the new plug-in's editor at its own size). A plug-in with only a floating window and no bar is replaced
  from its line in the fx list. Demos `replacewin` and `replaceplug`.
- The choice is the palette in choose mode, headed *Replace Delay on Vocal with*: the list of `fx.add`'s `kind`
  (effects for an effect, instruments for an instrument), the one in place marked *in its place now* and
  highlighted to start with. Choosing it again changes nothing.
- The new slot takes the old one's index and its `bypass`; it starts at its defaults (a new `FxId`). The old one's
  automation rows go (`drop_targets`, as `fx.remove`). One undo step, *Replace Delay with Tape echo*; ⌘Z brings
  back the old slot whole (kind, params, plug-in state, file, board, pads) and its automation.
- An instrument is replaced only by an instrument: the track's `midi_in` and drum map stay (`insert_fx` sets them
  only when there is none). A Drum machine replaced by another instrument: its pads go with it, the drum map stays.
- The palette also has *Replace fx…* (`fx.replace`): which fx of the selected track, then what takes its place.

## In the code

- `moody-core/src/replace.rs`: `fx.replace` (`replace`), `plays_notes`, `instrument_slot` (the kinds
  `track.add_instrument` takes: `piano`, `drums`, `drums:<kit>`, `sampler`, `modular`, instrument plug-ins),
  `carry_values` (built-in to built-in, same name and `Unit`, clamped). Tests in `moody-core/tests/it/mix.rs`.
- `moody-ui/src/fxlist.rs`: `FxListRow::replace` (`REPLACE_W` 46, 2 before the cross), drawn in
  `draw_fx_line` (11 px, faint, the accent under the pointer); in the header's list it opens the field
  (`fx_list_pointer`), in the inspector `press_fx_line` asks in the palette. Places `FXLIST_REPLACE` (`gestures/overlays.rs`) and `REPLACE` (`gestures/inspector.rs`).
- `moody-ui/src/mixer/mod.rs`: `choices(("fx.replace", "kind"))`, `own_instruments`. `mixer/window.rs`:
  `replacing` / `follow_replaced`, called around the action in `App::act`.
- *Replace fx…* in `FX` and `BOARD` (`context.rs`); in `IN_PLACE` (`menu.rs`), not in the menu bar.
- The darker list: theme token `raise` (dark `#1b1c24`, light `#ffffff`, the track controls' `--raise`),
  now the ground of everything that hangs (`kit::menu::frame`): menus, the lists, what they find. A line stands on
  the full `button` (`menu::thing`), `button_hover` under the pointer.

- `moody-ui/src/replacelist.rs`: the field (`ReplaceList`, `Under::List` / `Under::Window`), its keys
  (`replace_list_input`, before the palette in `app/keys.rs`), `MOST` 8 results of 28 high, the list under a window's name
  (230 wide, `Part::ReplaceList`, zone *Replace list*), `draw_replace_rows`. The fx list makes room for it in
  `fx_list_layout` (`FxListLayout::replace`). A window's name button: `FxWindowLayout::name`, as wide as drawn
  (`name_w`), place `WINDOW_NAME`.
- The plug-in host bar: `EditorBar::replace` (`BarChoice`s, from `bar_replacements` in `moody-ui/src/plugins.rs`), a
  press on the name pops an `NSMenu` (`offer_replacements` in `moody-plugins/src/window/mac.rs`); the choice comes
  back as `Tick::replace`, through a helper's `News::Tick`, and `Plugins::take_editor_replaces`.

## Not built

- The monitor's chain: `monitorfx.rs` refuses `fx.replace`.
- The host bar's menu is AppKit's menu, not Moody's field: typing jumps to a line, no search by any part of the name.
