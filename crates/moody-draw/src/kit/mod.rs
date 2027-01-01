//! The kit: the window's components, drawn the same way in every zone, as the design page
//! has them (`docs/design/details/`: `icons.md`, `mouse.md`, `headers.md`,
//! `mixer.md`, `top.md` and `status.md` say what each looks like). A zone lays out its own rects and
//! asks the kit to paint into them.
//!
//! The rules, so that the kit stays one thing an agent can build from:
//!
//! - A component only paints. It never reads the pointer, the keys or egui's responses:
//!   the zone takes its pointer from `pointer.rs` (`App::pointer_in`), names the place in
//!   the table of gestures, and passes what follows from it as a `State` (`State::at`
//!   does the common case). So a component cannot answer a press behind the table's back.
//! - What is on, a value, a level, is the caller's to pass. A component holds nothing
//!   from one frame to the next.
//! - Sizes are the design page's, as constants beside the component that uses them, and
//!   colours are the theme's fields: no number or colour of the design is typed in a zone
//!   for something the kit draws.
//! - Where a value maps to a place (a knob's angle, a fader's travel), the component has
//!   the mapping both ways, so the zone's drag and the drawing agree.
//! - `sheet.rs` draws every component in every state. A new component gets a row there;
//!   `tests/it/kit.rs` renders it in both themes for anyone to look at.
//!
//! What is here, and where the design page has it:
//!
//! | Component | File | Section | Status |
//! |---|---|---|---|
//! | `Icon` | `icon.rs` | `icons` | as built |
//! | the bold and the italic faces (`font::bold`, `font::italic`) | `font.rs` | Track Headers Compared `#try` (M S R) | as built |
//! | `HeadIcon`, the fx rack, the io arrows: a track header's own drawings | `icon.rs` | Track Headers Compared `#try` | as built; `Pin` ready to adopt |
//! | `State`, `Look` | `state.rs` | `mouse` | as built |
//! | icon button, letter button (M S R ø F), icon with a label, a group's ground | `button.rs` | `mouse`, `top`, `headers` | as built |
//! | chip, icon_chip (a word or a count on a ground) | `button.rs` | `headers` | ready to adopt: the headers that used them are gone |
//! | a header's buttons: an icon, the input of an armed track, there or not, the automation's mode word, `+n`; the ground a group of them rests on (`Theme::head_group`) | `button.rs` | Track Headers Compared `#try`, refined in `docs/design/track-controls` | as built |
//! | the chain's switch: the dot beside a header's fx button, and with its word at the top of the fx list; the polarity's button of the io list | `button.rs` | Track Headers Compared `#try` | as built |
//! | eye, fold triangle, count, close, window, cancel, bypass switch | `button.rs` | `hiding`, `takes`, `lower`, `plugins` | as built |
//! | track chip (an fx window's bar: the track's dot and name) | `button.rs` | `plugins` | as built |
//! | the version a built-in plays, with an arrow (`version`) | `button.rs` | `soundversions` | as built |
//! | word on a panel's line (Render's settings, the Editor's keys); in a group (Shown and Path, the click's sounds); a count (the click's splits) | `button.rs` | `lower`, `panels` | as built |
//! | form: a box, choices, push buttons, a panel's primary button | `form.rs` | `rest`, `panels` | as built |
//! | pan knob | `knob.rs` | Track Headers Compared `#try`, `mixer` | as built |
//! | fader with its meter in the travel (a strip); a groove and a cap (the monitor strip) | `fader.rs` | `mixer` | as built |
//! | level block: a header's meter and volume in one, its thin form, and in a list with its value in it (`value_in`) | `level.rs` | Track Headers Compared `#try` | as built |
//! | a track's level in a headphone mix: the main mix's, following it, the mix's own, added, left out (`mix`) | `level.rs` | `cues` | as built |
//! | level meter | `meter.rs` | `mixer` | as built |
//! | labelled value, a value being typed, a filter | `value.rs` | `top`, `hiding` | as built |
//! | an automation row's header: its dot, the mark after its name, the snowflake of a frozen row, the cross, the words of the add row; the value's bar with its text; a name on as many lines as fit | `button.rs`, `value.rs` | Track Headers Compared `#try` (`autoRows`) | as built |
//! | menu: frame, line, lit line, separator, heading | `menu.rs` | `rest` | as built, but see `menu.rs` on the lit line |
//! | menu: a list hanging from a button: its `title`, its things (`thing`), `choice`, `add` | `menu.rs` | `replace` | as built |
//! | menu: a version's line with what is new in it (`version`), the words under a list (`foot`) | `menu.rs` | `soundversions` | as built |
//! | menu: a line that opens a submenu (`more`), the submenu beside it | `menu.rs` | `menus` | as built |
//! | menu: the filter typed at its top (`query`), a line it found (`found`) | `menu.rs` | `menufilter` | as built |
//! | tooltip | moody-ui's `tooltip.rs`: it reads the zone's pointer | `mouse` | as built |
//! | a comment's pin | `comment.rs` | `comments` | as built |
//! | what `⌥` will do, a badge beside the pointer | `pencil.rs` | `tools` | as built |
//! | the status line's pieces and message | `status.rs` | `status` | as built |
//! | a parameter's row (a built-in's, a plug-in's), a switch's or a choice's | `param.rs` | `plugins`, `mixer` | as built |
//! | one of a few: side by side, or a button and the list it opens, with a grid for notes | `pick.rs` | `fxpanels` | as built |
//! | two values in a row: a bar with an end for each, a time that is a note or its own | `span.rs` | `fxpanels` | as built |
//! | what plays a value by MIDI: its tag, the ring where the knob stands, a row that learns, the bar's button | `tag.rs` | `midilearn` | as built |
//! | a MIDI controller's controls: the dial with its arc and ring, a slide, a pad, keys, their names and frames | `control.rs` | `controller` | as built |
//! | the pad a drum part's sections are placed on, a section's dot, the line through them | `pad.rs` | `follow` | as built |
//! | a colour swatch to choose, ringed when in force or under the pointer | `swatch.rs` | `info` | as built |
//! | the trackpad cut into pads, a pad lit by a hit, one chosen, one empty | `trackpad.rs` | `trackpad` | as built |
//! | the sign that listens for voice commands, and the strip with its words | `voice.rs` | `voice` | as built |
//! | practising a section: the card of its settings, the bar over the foot of the lanes, the loop's edge | `practice.rs` | `practice` | as built |
//! | what is said to Moody, the answer and the words to say next, at the foot of the lanes | `spoken.rs` | `agent` | as built |
//! | an effect's two settings, *A \| B*, and what its level's row says while it is matched | `twosettings.rs` | `compare` | as built |
//! | what went wrong with a take: the marks on its wave, a small wave for each kind, the list behind the count | `trouble.rs` | `takemarks` | as built |
//! | what the mix is held against: *Mix \| Reference*, its waveform with the passage, the bar that says it is not the mix | `reference.rs` | `reference` | as built |

pub mod button;
pub mod comment;
pub mod control;
pub mod fader;
pub mod font;
pub mod form;
pub mod icon;
pub mod knob;
pub mod level;
pub mod menu;
pub mod meter;
pub mod pad;
pub mod param;
pub mod pencil;
pub mod pick;
pub mod practice;
pub mod reference;
pub mod sheet;
pub mod span;
pub mod spoken;
pub mod state;
pub mod status;
pub mod swatch;
pub mod tag;
pub mod trackpad;
pub mod trouble;
pub mod twosettings;
pub mod value;
pub mod voice;

pub use icon::Icon;
pub use state::{Look, State};
