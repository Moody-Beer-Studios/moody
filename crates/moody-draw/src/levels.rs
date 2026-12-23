//! Levels and pans as the window writes them. The fader's law is the document's
//! (`moody_model`), so that automation moves along it too.

pub use moody_model::{fader_db, fader_pos};

/// The level a fader at its foot sets: silence, shown as −∞.
pub const FLOOR_DB: f64 = moody_model::FADER_FLOOR_DB;
pub const TOP_DB: f64 = moody_model::FADER_TOP_DB;

/// A level as the strips show it.
pub fn db_text(db: f64) -> String {
    if db <= FLOOR_DB + 1e-6 { "−∞".into() } else { moody_dsp::fx::db_text(db) }
}

/// A pan as the knob shows it: "C", "L30", "R100".
pub fn pan_text(pan: f64) -> String {
    match (pan * 100.0).round() as i64 {
        0 => "C".into(),
        n if n < 0 => format!("L{}", -n),
        n => format!("R{n}"),
    }
}
