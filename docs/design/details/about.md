# About window

Builder details for the design page's `#about` (What Moody is built on, and under which licences). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

23a · About window

## What Moody is built on, and under which licences

One more window over the main one, in the settings window's frame: the open-source components, and the text of each one's licence.

as built

- **It opens** from the first line of the application menu, *About Moody*, which takes the place of the system's own About panel, and from the palette (`about.open`, *About Moody*; *licences*, *credits*, *version* and *open source* find it). Opening the palette or Settings closes it, and opening it closes them. Try *About Moody* above: eight of the components are in the mock, of the 386 the app lists.
- **The frame** is Settings': 920 × 620 in the middle of the window, or as much of that as the window has room for, over the scrim, radius 8, a one-point line at the edge.
- **The head** is 46 tall. *About Moody* in 13 points, 18 from the left, and Moody's version (0.1.0) beside it in 10-point mono, faint. A filter in the form's field box, 26 high, from 16 right of the column's edge to 16 from the right edge, with *Filter the components by name or licence* in faint and the accent caret. Typing always goes to it.
- **The column at the left** is 320 wide. A count line, 30 tall, in 11-point faint (*386 components*, or *12 of 386 components* while filtered). Then a line of 28 for each component: its name in 13 points, its version in 10-point mono, faint, right after it, and at the right the licence it is taken under, 11-point dim (*MIT*, *Apache-2.0*, *MIT AND Unicode-3.0*). The chosen line has the `line` colour as its ground, radius 5, inset 6 at the sides. A thin scroll bar at the column's right edge.
- **The pane at the right** starts with a heading 84 tall: the name in 17 points with the version in faint mono beside it; under it, 11-point dim, *Under MIT* or *Published under MIT OR Apache-2.0, taken under MIT*; under that the repository's address, faint. A rule. Then the full text of each licence in 10.5-point mono, dim, wrapped to the pane, scrolling on its own with a thin bar of its own. A component taken under more than one has each text under the licence's name in 11-point faint.
- **Nothing found:** the pane says *Nothing is called “…”* in faint, centred.
- **The foot** is 26 tall: *Moody is built on these open-source components. Their licences ask that these notices go with it.* in 11-point faint.

| Input                         | Does                                                           |
|-------------------------------|----------------------------------------------------------------|
| Click on a component's line   | Shows it, on the press.                                        |
| Click elsewhere in the window | Nothing.                                                       |
| Click beside it (the scrim)   | Closes it.                                                     |
| Wheel                         | Scrolls the column or the text, whichever the pointer is over. |
| Typing                        | Filters by name or licence: every word must match.             |
| ↑ ↓                           | Choose the previous or next component.                         |
| Page Up Page Down             | Scroll the text by a page.                                     |
| Esc                           | Closes it.                                                     |

**Where the notices come from**

- `tools/licences.sh` writes `crates/moody-ui/about/notices.txt` from `Cargo.lock` with cargo-about (`tools/about.toml`, `tools/about.hbs`). `tools/check.sh` fails when the notices are stale, and `cargo deny check licenses` (`deny.toml`) holds every dependency to licences a closed-source Moody could ship.
- The mock's texts are shortened where a licence is long, and its holders are stand-ins but midir's. The mock's window is drawn at radius 8 as the app has it; the settings window above it is still drawn at 10.

**In the code**

- `crates/moody-ui/src/about.rs`: `WIDTH`, `HEIGHT`, `HEAD_H`, `LIST_W`, `COUNT_H`, `ROW_H`, `HEADING_H`, `PART_H`, `FOOT_H`, `TEXT_FONT`. `gestures/overlays.rs`: `ABOUT_ROW`, `ABOUT_REST`, `ABOUT_BESIDE`, `ABOUT_OPEN`. `menubar.rs`: the system's About replaced. `menu.rs`.

The About window's notes row and its filter in the left column are proposed with `#updates`: see `updates.md`, "About Moody".
