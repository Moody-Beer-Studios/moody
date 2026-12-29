# Palette

Builder details for the design page's `#palette` (Every action, one list). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

21 · Palette

## Every action, one list

⌘K. There are no prefixes to learn: you type, and what matches is there.

as built

Try *Palette* above. It is 560 points wide (less in a narrow window), a seventh of the way down the window and never less than 48 points, over a scrim. A query line, ten rows, and a line of hints. It has four states, and the hint line always says which keys work in the one you are in.

| State    | Shows                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Keys                                                                      |
|----------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------|
| Search   | A row an action: its title (faint when there is nothing for it to work on), *via …* when another name matched, its id in small, and its key at the right. A setting shows its value there. The eight you used last lead an empty list.                                                                                                                                                                                                                              | Enter runs · Tab asks for options · ⌘B binds a key or a switch · Esc closes           |
| Options  | The action's title, then a row a parameter: its name in words (*Pull at most*, not `max_shift`), the fields lined up after the longest name, a field showing faint what it is when left empty (its default, or *required*), and under it what it means. A field whose values the window knows (the track a timing action follows, a preset) lists under its explanation those that what is typed matches, and shows faint the rest of the best one after the caret. | Enter runs, with the name shown · Tab moves on, taking it · Esc goes back |
| A choice | The title and *type to narrow*, then the choices, each with a note (a plug-in's maker, an arrangement's length). An action that asks for one argument this way and has others goes on to them with Tab, the choice filled in: *Align timing to track* lists the tracks to follow, the one holding the selection last.                                                                                                                                               | Enter chooses · Tab sets the other options · Esc goes back                |
| Bind     | *Press the key, or step on the switch, for …* A taken key says whose it is; pressing it again moves it here.                                                                                                                                                                                                                                                                                                                                                                                | Any key · Esc goes back                                                   |

- The one list holds the window's commands, macros, visibility sets, arrangements and settings (*Setting: Track height*).
- The palette is also how Moody asks. A new arrangement's name, the recent projects at start, what to do with a MIDI file that has a tempo map of its own: each is the palette with a question in its first line and the answers as rows. There are no dialogs.
- Problems with the config files show in the hint line while the query is empty.

**In the code**

- `crates/moody-ui/src/palette.rs`: `WIDTH` 560, `ROWS` 10, `RECENT` 8, `CHOICES_SHOWN` 6 (the values a field lists); a parameter's words are `Param::labelled` in `moody-core`'s `args.rs`, else its name with spaces.
