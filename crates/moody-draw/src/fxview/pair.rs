//! Two values of a built-in in one row of its panel (the design page's `fxpanels`): a time,
//! which is a note of the tempo or its own, and a bar with two ends, what the cuts let
//! through. They stay two parameters, each set, automated and stored under its name; this
//! says which go together, where a press lands in their row and what a drag makes of them.

use super::panel::Line;
use crate::kit::param;
use egui::{Pos2, Rect};
use moody_dsp::fx::{ParamDesc, Unit, delay, hz_text};

/// The bar of the cuts runs over what is heard.
const LOW_HZ: f64 = 20.0;
const HIGH_HZ: f64 = 20_000.0;
/// A press this far from both ends takes both, points.
const BETWEEN: f32 = 16.0;

/// The tempo a page on the web goes by, and the pictures.
pub const PICTURE_BPM: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pair {
    /// `own` counts while `note` is Off.
    Time { note: ParamDesc, own: ParamDesc },
    /// What is let through, from `low` to `high`; the Compressor's detector has a low end alone.
    Cuts { low: ParamDesc, high: Option<ParamDesc> },
}

/// An end of a bar with two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Low,
    High,
    Both,
}

const LOWS: [&str; 3] = ["low_cut", "key_hp", "sidechain_hp"];
const HIGHS: [&str; 3] = ["high_cut", "key_lp", "bandwidth"];
const OWNS: [&str; 3] = ["time", "rate", "length"];

impl Pair {
    /// The pair that `name`, one of `descs`, is shown in.
    pub fn of(descs: &[ParamDesc], name: &str) -> Option<Pair> {
        let any = |names: &[&str]| descs.iter().find(|d| names.contains(&d.name)).copied();
        if LOWS.contains(&name) || HIGHS.contains(&name) {
            let (low, high) = (any(&LOWS)?, any(&HIGHS));
            return (high.is_some() || low.name == "sidechain_hp").then_some(Pair::Cuts { low, high });
        }
        if name != "note" && !OWNS.contains(&name) {
            return None;
        }
        let note = any(&["note"]).filter(|d| matches!(d.unit, Unit::Choice(names) if names[0] == "Off"))?;
        Some(Pair::Time { note, own: any(&OWNS)? })
    }

    /// Its two values: the note and the time, or the low end and the high.
    pub fn members(&self) -> (ParamDesc, Option<ParamDesc>) {
        match *self {
            Pair::Time { note, own } => (note, Some(own)),
            Pair::Cuts { low, high } => (low, high),
        }
    }

    /// The value its row goes by.
    pub fn lead(&self) -> &'static str {
        match self {
            Pair::Time { own, .. } => own.name,
            Pair::Cuts { low, .. } => low.name,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Pair::Time { own, .. } => own.title,
            // A gate's and a compressor's are of what they go by, not of what is heard.
            Pair::Cuts { low, .. } if low.name != "low_cut" => "Listens to",
            Pair::Cuts { .. } => "Cuts",
        }
    }
}

/// Whether the row of `lead` holds the high end `name` too.
pub fn holds(lead: &str, name: &str) -> bool {
    LOWS.contains(&lead) && HIGHS.contains(&name)
}

/// `lines` with a row for each pair in `descs`, where the first of the two was.
pub fn fold(descs: &[ParamDesc], lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        let line = match line {
            Line::Row(name) => Line::Row(Pair::of(descs, name).map_or(name, |p| p.lead())),
            heading => heading,
        };
        if !matches!(line, Line::Row(_)) || !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

/// The note's length in what `own` is of: its milliseconds, or how often it comes round.
pub fn own_of_note(own: &ParamDesc, note: f64, bpm: f64) -> f64 {
    let ms = delay::note_ms(note, bpm);
    let value = if own.unit == Unit::Hz { 1000.0 / ms } else { ms };
    value.clamp(own.min, own.max)
}

/// The note nearest to a time or a rate of its own, by its ratio.
pub fn note_of_own(own: &ParamDesc, value: f64, bpm: f64) -> f64 {
    let ms = if own.unit == Unit::Hz { 1000.0 / value.max(1e-6) } else { value.max(1e-6) };
    let far = |note: &usize| (delay::note_ms(*note as f64, bpm) / ms).ln().abs();
    (1..delay::NOTES.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(1) as f64
}

/// Where a frequency stands along the bar, from 0 to 1.
pub fn at(hz: f64) -> f64 {
    ((hz / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln()).clamp(0.0, 1.0)
}

fn hz(at: f64) -> f64 {
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(at.clamp(0.0, 1.0))
}

/// The two ends of the bar of `values`: where there is no high one, all above the low.
pub fn ends(high: Option<&ParamDesc>, values: (f64, f64)) -> (f64, f64) {
    (values.0, if high.is_some() { values.1 } else { HIGH_HZ })
}

/// How far both ends can go together, as places of the low one.
fn room(low: &ParamDesc, high: &ParamDesc, (a, b): (f64, f64)) -> (f64, f64) {
    let wide = at(b) - at(a);
    (at(low.min).max(at(high.min) - wide), at(low.max).min(at(high.max) - wide))
}

/// The end a press at `x` in `row` takes: the nearest, or both between them, where they have
/// room to move.
pub fn end_at(row: Rect, low: &ParamDesc, high: Option<&ParamDesc>, now: (f64, f64), x: f32) -> End {
    let Some(high) = high else { return End::Low };
    let place = |hz: f64| row.left() + row.width() * at(hz) as f32;
    let (a, b) = (place(now.0), place(now.1));
    let (from, to) = room(low, high, now);
    match () {
        _ if x - a > BETWEEN && b - x > BETWEEN && to - from > 0.01 => End::Both,
        _ if (x - a).abs() < (x - b).abs() || x < a => End::Low,
        _ => End::High,
    }
}

/// The ends after a drag of `end` by `by` of the bar's width from `was`. The ends keep their
/// ranges and do not cross; both move as wide apart as they were.
pub fn dragged(low: &ParamDesc, high: Option<&ParamDesc>, end: End, was: (f64, f64), by: f64) -> (f64, f64) {
    if by == 0.0 {
        return was;
    }
    let moved = |of: f64| hz(at(of) + by);
    match (end, high) {
        (End::High, Some(high)) => (was.0, moved(was.1).clamp(high.min, high.max).max(was.0)),
        (End::Both, Some(high)) => {
            let (from, to) = room(low, high, was);
            let a = (at(was.0) + by).clamp(from, to.max(from));
            let wide = at(was.1) - at(was.0);
            (hz(a).clamp(low.min, low.max), hz(a + wide).clamp(high.min, high.max))
        }
        _ => (moved(was.0).clamp(low.min, low.max).min(was.1), was.1),
    }
}

/// Where one control of both ends stands, 0 to 1: from the lowest to the highest place where
/// both keep to their ranges, as wide apart as they are.
pub fn both_at(low: &ParamDesc, high: &ParamDesc, now: (f64, f64)) -> f64 {
    let (from, to) = room(low, high, now);
    if to - from < 1e-9 { 0.0 } else { ((at(now.0) - from) / (to - from)).clamp(0.0, 1.0) }
}

/// Both ends with that control at `part`.
pub fn both_to(low: &ParamDesc, high: &ParamDesc, now: (f64, f64), part: f64) -> (f64, f64) {
    let (from, to) = room(low, high, now);
    dragged(low, Some(high), End::Both, now, from + (to - from) * part - at(now.0))
}

/// Whether each end is as far out as it goes, where it cuts nothing.
fn open((a, b): (f64, f64)) -> (bool, bool) {
    (a <= LOW_HZ + 0.5, b >= HIGH_HZ - 0.5)
}

/// What is let through, in words. An end that cuts nothing is not said.
pub fn cuts_text(now: (f64, f64)) -> String {
    let short = |hz: f64| if hz >= 1000.0 { format!("{:.1}k", hz / 1000.0) } else { format!("{hz:.0}") };
    match open(now) {
        (true, true) => "everything".into(),
        (true, false) => format!("up to {}", hz_text(now.1)),
        (false, true) => format!("from {}", hz_text(now.0)),
        (false, false) => format!("{} – {} Hz", short(now.0), short(now.1)),
    }
}

/// The end a click at `p` on the words lets be typed: the one it is on, or the one said.
pub fn typed_end(row: Rect, high: bool, now: (f64, f64), p: Pos2) -> End {
    match open(now) {
        _ if !high => End::Low,
        (true, false) => End::High,
        (false, true) => End::Low,
        _ if p.x < row.right() - param::value_rect(row).width() * 0.5 => End::Low,
        _ => End::High,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};
    use moody_dsp::fx::{BUILTINS, builtin};

    fn cuts(name: &str) -> (ParamDesc, Option<ParamDesc>) {
        let descs = builtin(name).unwrap().params;
        let low = descs.iter().find(|d| LOWS.contains(&d.name)).unwrap();
        let Some(Pair::Cuts { low, high }) = Pair::of(descs, low.name) else { panic!("{name} has cuts") };
        (low, high)
    }

    #[test]
    fn every_cut_and_every_time_with_a_note_shares_a_row() {
        for b in BUILTINS {
            let lines = fold(b.params, super::super::panel::lines(b.params, |d| d.group));
            for name in ["high_cut", "key_lp", "note"] {
                let alone = lines.contains(&Line::Row(name));
                assert!(!alone || b.name == "wah" || b.name == "stutter", "{name} of {} is alone", b.name);
            }
        }
    }

    #[test]
    fn a_press_between_the_ends_moves_both_as_wide_as_they_were() {
        let (low, high) = cuts("delay");
        let high = high.unwrap();
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 28.0));
        let was = (100.0, 5000.0);
        let x = |hz: f64| 200.0 * at(hz) as f32;
        assert_eq!(end_at(row, &low, Some(&high), was, x(700.0)), End::Both);
        assert_eq!(end_at(row, &low, Some(&high), was, x(100.0) + 10.0), End::Low);
        assert_eq!(end_at(row, &low, Some(&high), was, x(5000.0) + 40.0), End::High);
        let (a, b) = dragged(&low, Some(&high), End::Both, was, 0.1);
        assert!((a / b - 100.0 / 5000.0).abs() < 1e-9 && a > 150.0, "{a} – {b}");
        // It stops where the first of them does, still as wide.
        let (a, b) = dragged(&low, Some(&high), End::Both, was, 1.0);
        assert!((a / b - 100.0 / 5000.0).abs() < 1e-9 && (b - 20_000.0).abs() < 1.0, "{a} – {b}");
        assert_eq!(dragged(&low, Some(&high), End::Both, was, 0.0), was);
        // One alone keeps its range, and does not pass the other.
        assert_eq!(dragged(&low, Some(&high), End::Low, (100.0, 1200.0), 1.0), (1200.0, 1200.0));
    }

    #[test]
    fn one_control_goes_from_where_the_low_end_stops_to_where_the_high_one_does() {
        let (low, high) = cuts("delay");
        let high = high.unwrap();
        let was = (200.0, 2000.0);
        for part in [0.0, 0.3, 1.0] {
            let now = both_to(&low, &high, was, part);
            assert!((now.1 / now.0 - 10.0).abs() < 1e-6, "as wide: {now:?}");
            assert!((both_at(&low, &high, now) - part).abs() < 1e-6, "{part}: {now:?}");
        }
    }

    #[test]
    fn a_note_becomes_its_own_time_and_back() {
        for (name, ms_or_hz) in [("delay", 375.0), ("tremolo", 1000.0 / 375.0)] {
            let descs = builtin(name).unwrap().params;
            let Some(Pair::Time { own, .. }) = Pair::of(descs, "note") else { panic!("{name} has a time") };
            let note = delay::NOTES.iter().position(|n| *n == "1/8 D").unwrap() as f64;
            let value = own_of_note(&own, note, 120.0);
            assert!((value - ms_or_hz).abs() < 1e-6, "{name}: {value}");
            assert_eq!(note_of_own(&own, value * 1.05, 120.0), note);
        }
    }

    #[test]
    fn an_end_that_cuts_nothing_is_not_said() {
        assert_eq!(cuts_text((20.0, 20_000.0)), "everything");
        assert_eq!(cuts_text((20.0, 6000.0)), "up to 6.00 kHz");
        assert_eq!(cuts_text((100.0, 20_000.0)), "from 100 Hz");
        assert_eq!(cuts_text((100.0, 8000.0)), "100 – 8.0k Hz");
        assert!(cuts("compressor").1.is_none());
    }
}
