//! What Moody's window draws with no system behind it: the kit of components (`kit`), the
//! theme, the built-ins' pictures (`fxview`), and the small pieces they stand on (a line
//! cut to fit, a typed value, a meter's reading, the fader's law in words). Nothing here
//! reads a file, starts a thread or asks egui for the pointer, so the same code draws in the
//! app and on a page on the web.

pub mod field;
pub mod fxview;
pub mod kit;
pub mod levels;
pub mod meter;
pub mod packed;
pub mod scroll;
pub mod theme;
