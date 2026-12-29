# The design page, pulled from its artifact

Moody Window Layout: https://claude.ai/artifact/J34MeavF4a18xnHGDh5W5x

Published as Version 335 on 2026-12-29 (`#pinned` proposed: Master and Monitor on one line; 331: `#practice`: its settings card whole again, and a conversation's head in `#comments`; 330: `#compare` drawn again: two settings of an effect and a level matched to what goes in; 329: `#takemarks` drawn again: a clip is a spike, shown while recording too; 328: `#setlist` proposed: a show from a setlist, each song a project of its own; 327: `#projects` decided, as drawn; 326: `#cues` decided, as drawn; 325: `#projects` proposed: several songs open, copying between them; 324: `#whatchanged` proposed: two versions of a song compared, heard and brought back from; 323: `#show` proposed: stems, click and pedal changes for a live player, counted in together and checked; 322: `#cues` proposed: a headphone mix for each musician; 320: `#groove` proposed: a played groove on another part; 319: `#practice` proposed: a section on repeat, counted in, slow at first; 318: `#rendermissing` and `#sharing` decided, as drawn; 317: `#midiactions` decided, as drawn; 316: `#linked` and `#variations` decided, as drawn; 315: `#rendermissing` and `#sharing` proposed: what a render is without, a song packed for a bandmate; 314: `#takemarks` proposed: what went wrong with a take; 313: `#midiactions` proposed: a footswitch that records; 312: `#linked` and `#variations` proposed: copies that stay the same, a section that plays differently once; 311: `#compare` and `#reference` proposed; 310: `#voice` and `#retry` decided, as drawn; 309: `#agent` decided, as drawn; 308: `#voice` proposed: record with your voice; 307: `#agent` proposed: talk to Moody, an agent that hands out jobs; 306: `#midilearn`: knobs that turn without end; 305: `#controller` decided, as drawn; 304: `#controller` proposed: your MIDI controller as a panel; 303: `#fxpanels` and `#midilearn` decided, a drag between two ends moves both; 302: `#midilearn` proposed: an effect's settings played by MIDI; 301: `#fxpanels` proposed: every effect's settings, easier to use; 300: `#fades`: a new fade is Linear; 299: the dot on the curve that bends a fade, decided; 298: proposed; 297: `#fades` decided, as drawn; 296: `#fades` proposed: a fade's shape chosen from a list; panels close at the left on macOS again; 295: the strips, the track list, Settings and the Editor's line as Moody has them; 294: `#plugins`: bypass is one circle everywhere; menus, the fx and io lists as one look; 293: panels close at the left on macOS; 292: `#tomidi` decided, Loudness too; 291: `#tomidi` decided, as drawn but for Loudness, reworded; 290: `#audioset` decided, as drawn; 289: `#inputs` decided, as drawn; 288: `#audioset` proposed: Settings › Audio laid out again; 287: `#hiding`: no line that counts hidden tracks; 286: `#inputs` proposed: an input that is not there; 285: `#tomidi`: chords too, found by a small network; 284: `#items`: Moody chooses how to stretch; 283: `#soundversions` decided, as drawn; 282: proposed: versions of instruments, effects and stretching; 281: `#items`: stretched as a voice or as held chords; 279: `#clickpitch` decided, as drawn; 278: `#headers`: the master's and the monitor's rows resized and hidden each on its own; 277: `#clickpitch` proposed: a pitch for each click; 276: `#renders` decided, clips shown while it renders; 275: `#updates` decided, as drawn; 274: where Moody is, only when it stops updates; 273: About's filter over its components; 272: the version at the top of Settings → Updates, every version's notes in About; 271: a setting for showing What's changed after an update; 270: *Restart and install* in What's new before the install; 269: *Install updates*, not "goes in"; 268: links and pictures in What's changed; 267: the status line's sign is an icon with a card; 266: `#updates` proposed: new versions of Moody, downloaded, checked and put in at a restart, then What's changed; 265: `#autoedit` decided; 264: the lift goes by the selection, a drag on a line; 263: `#strum` decided: strum on ⇧-drag at a note's start or end).

The artifact is the source of truth for the design. Comments made on it in Claude Desktop fix it
there, so it can be ahead of this folder. Pull before changing anything here (`tools/design-pull.sh`,
see CLAUDE.md, "The design page").

It holds designs only. What is built of each feature is in `../STATUS.md`; the details for whoever
builds it (sizes, the code, gestures, tests) in `../details/<id>.md`.

- `index.html`: the frame: the board, a card or the log is drawn into it by `board.js`, and the mock
  sits under it (or in a card, under its title). `board.css` styles the board, `page.css` the mock.
- `features/<id>.html`: a card per feature, `<article data-area data-status data-date>`. Status is
  `proposal` (waiting on the user), `part` (decided, a part still proposed) or `decided`. The card
  has its title, a line, `.tries` (the mock's states, `DEMOS` names), `.what`, `ul.decided` (each
  `li` with `data-date`: the decision log is made of these) and `ul.todo` (open design questions).
  `features/list.json` lists the ids.
- `mock/`: the mock's script, in parts loaded in order by `index.html`. They share one scope:
  a name declared in one part is seen in the others. Each part starts with what it holds.

On claude.ai the page opens in Claude Desktop and Chrome. Safari shows only "not supported in
this browser": claude.ai's viewer does not serve an artifact of several files there (seen
2026-11-25). Locally every browser shows it.

To look at it locally, serve `docs/design` (the `design-page` launch configuration) and open
`/window-layout/`. A card is `/window-layout/#<id>`, the log `#log`.
