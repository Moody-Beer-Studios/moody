//! Which rows a built-in's panel has, and in what order (the design page's `fxpanels`): what
//! it is for comes first and Mix or the output level last, a value that does nothing in the
//! mode chosen has no row, Freeze and Hold are a big button under the picture, and a few
//! switches stand together in one row. The values themselves, their names and their numbers
//! are the built-in's; a row that is not shown keeps its value.

use super::pair;
use super::panel::Line;
use crate::kit::{param, pick};
use egui::Rect;
use moody_dsp::fx::{ParamDesc, amp, own_level, tape};

/// The big button, and the room it takes under the picture.
pub const BIG_H: f32 = 22.0;
pub const BIG_ROOM: f32 = 28.0;

/// The rows of `builtin` by the value each goes by. One that is not named keeps its place
/// after those that are.
fn order(builtin: &str) -> &'static [&'static str] {
    match builtin {
        "compressor" => &["threshold", "ratio", "knee", "attack", "release", "makeup", "sidechain_hp", "detection", "mix"],
        "saturator" => &["shape", "drive", "tone", "output", "mix"],
        "distortion" => &["clip", "drive", "tone", "tight", "clean", "level"],
        "fuzz" => &["fuzz", "tone", "bias", "octave", "gate", "clean", "level"],
        "reverb" | "plate" => &["size", "decay", "predelay", "damping", "modulation", "low_cut", "width", "mix"],
        "shimmer" => &["pitch", "shimmer", "size", "decay", "damping", "modulation", "low_cut", "width", "mix"],
        "spring" => &["springs", "decay", "tension", "drip", "low_cut", "mix"],
        "gated" => &["length", "release", "threshold", "size", "decay", "low_cut", "width", "mix"],
        "reverse" => &["length", "curve", "size", "decay", "low_cut", "mix"],
        "cloud" => &["grain", "density", "spread", "pitch", "feedback", "decay", "damping", "width", "mix"],
        "delay" => &["time", "right", "feedback", "mode", "low_cut", "duck", "diffuse", "mix"],
        "tape" => &["time", "heads", "feedback", "character", "wow", "flutter", "drive", "age", "mix"],
        "multi_tap" => &["grid", "steps", "swing", "feedback", "spread", "tone", "low_cut", "mix"],
        "tremolo" => &["mode", "rate", "depth", "shape", "rise"],
        "wah" => &["mode", "pedal", "sense", "speed", "note", "range", "peak", "mix"],
        "octaver" => &["mode", "sub_2", "sub_1", "dry", "up_1", "tone"],
        _ => &[],
    }
}

/// Whether `name` does nothing with the other values as they are.
fn idle(builtin: &str, name: &str, value: &dyn Fn(&str) -> f64) -> bool {
    let is = |of: &str, n: usize| value(of).round() == n as f64;
    match (builtin, name) {
        ("wah", "pedal") => !is("mode", 0),
        ("wah", "sense" | "speed") => !is("mode", 1),
        ("wah", "note") => !is("mode", 2),
        // A capture has the sag of the amp it is of.
        ("amp", "sag") => is("model", amp::CAPTURE),
        ("utility", "width") => value("mono") >= 0.5,
        _ => false,
    }
}

/// The switch of `builtin` that is a big button under its picture.
pub fn big(builtin: &str) -> Option<&'static str> {
    match builtin {
        "reverb" | "shimmer" | "plate" | "cloud" => Some("freeze"),
        "stutter" => Some("hold"),
        _ => None,
    }
}

/// What the big button of `name` says.
pub fn big_word(name: &str, on: bool) -> &'static str {
    match (name, on) {
        ("hold", false) => "Hold",
        ("hold", true) => "Holding",
        (_, false) => "Freeze",
        (_, true) => "Frozen",
    }
}

/// The switch in the row of `name`, beside its bar: a value Moody can set by itself.
fn auto(builtin: &str, name: &str) -> Option<&'static str> {
    match (builtin, name) {
        ("compressor", "makeup") => Some("auto_makeup"),
        ("saturator", "output") => Some("auto_gain"),
        _ => None,
    }
}

/// The lines of `builtin` as its panel has them, from its values' own in `lines`.
pub fn arranged(builtin: &str, descs: &[ParamDesc], lines: Vec<Line>, value: &dyn Fn(&str) -> f64) -> Vec<Line> {
    let elsewhere = |name: &str| {
        big(builtin) == Some(name)
            || descs.iter().any(|d| auto(builtin, d.name) == Some(name))
            || builtin == "utility" && name == "phase_right"
    };
    let order = order(builtin);
    let place = |line: &Line| match line {
        Line::Row(name) => order.iter().position(|n| n == name).unwrap_or(order.len()),
        Line::Heading(_) => order.len(),
    };
    let mut lines = pair::fold(descs, lines);
    lines.retain(|line| !matches!(line, Line::Row(name) if elsewhere(name) || idle(builtin, name, value)));
    lines.sort_by_key(place);
    lines
}

/// Switches in a row of their own or beside a bar: the row's title and what they say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switches {
    pub title: &'static str,
    pub names: &'static [&'static str],
    /// They stand beside the bar of the row's value, which is drawn and dragged as ever.
    pub beside: bool,
}

/// The switches in the row of `desc`.
pub fn switches(builtin: &str, desc: &ParamDesc) -> Option<Switches> {
    if auto(builtin, desc.name).is_some() {
        return Some(Switches { title: desc.title, names: &["Auto"], beside: true });
    }
    match (builtin, desc.name) {
        ("tape", "heads") => Some(Switches { title: desc.title, names: &["1", "2", "3"], beside: false }),
        ("utility", "phase_left") => Some(Switches { title: "Invert", names: &["Left", "Right"], beside: false }),
        _ => None,
    }
}

/// The switch in the row of `desc` where that is the level Moody matches to what goes into the
/// built-in: *Match*, or *Auto* while the built-in works it out from its settings.
pub fn matching(builtin: &str, desc: &ParamDesc, auto: bool) -> Option<Switches> {
    let names: &[&str] = if auto { &["Auto"] } else { &["Match"] };
    (own_level(builtin) == Some(desc.name)).then_some(Switches { title: desc.title, names, beside: true })
}

impl Switches {
    /// Where they are in `row`.
    pub fn rects(&self, row: Rect) -> Vec<Rect> {
        match self.beside {
            true => vec![param::switch_rect(row, self.title, self.names[0])],
            false => pick::sides(row, self.title, 0.0, self.names).unwrap_or_default(),
        }
    }
}

/// Which of the switches in the row of `name` are on.
pub fn lit(builtin: &str, name: &str, value: &dyn Fn(&str) -> f64) -> Vec<bool> {
    if let Some(auto) = auto(builtin, name) {
        return vec![value(auto) >= 0.5];
    }
    match name {
        "heads" => {
            let set = tape::HEAD_SETS.get(value(name).round().max(0.0) as usize).copied().unwrap_or_default();
            ["1", "2", "3"].iter().map(|head| set.contains(head)).collect()
        }
        _ => ["phase_left", "phase_right"].iter().map(|n| value(n) >= 0.5).collect(),
    }
}

/// What a press on switch `n` in the row of `name` sets; nothing for the last head that plays.
pub fn pressed(builtin: &str, name: &str, n: usize, value: &dyn Fn(&str) -> f64) -> Option<(&'static str, f64)> {
    let mut lit = lit(builtin, name, value);
    let on = lit.get_mut(n)?;
    *on = !*on;
    let to = if *on { 1.0 } else { 0.0 };
    if let Some(auto) = auto(builtin, name) {
        return Some((auto, to));
    }
    if name != "heads" {
        return Some((["phase_left", "phase_right"][n], to));
    }
    let heads: Vec<&str> = ["1", "2", "3"].into_iter().zip(&lit).filter(|(_, on)| **on).map(|(head, _)| head).collect();
    let set = heads.join(" + ");
    tape::HEAD_SETS.iter().position(|s| *s == set).map(|at| ("heads", at as f64))
}

#[cfg(test)]
mod tests {
    use super::super::panel::lines;
    use super::*;
    use moody_dsp::fx::BUILTINS;

    fn rows(name: &str, set: &[(&str, f64)]) -> Vec<&'static str> {
        let builtin = BUILTINS.iter().find(|b| b.name == name).unwrap();
        let value = |n: &str| {
            let given = set.iter().find(|(of, _)| *of == n).map(|(_, v)| *v);
            given.unwrap_or_else(|| builtin.params.iter().find(|d| d.name == n).unwrap().default)
        };
        let lines = arranged(name, builtin.params, lines(builtin.params, |d| d.group), &value);
        lines.iter().filter_map(|l| if let Line::Row(name) = l { Some(*name) } else { None }).collect()
    }

    #[test]
    fn every_name_in_an_order_is_a_row_of_that_built_in() {
        for builtin in BUILTINS {
            for name in order(builtin.name) {
                assert!(builtin.params.iter().any(|d| d.name == *name), "{} has no {name}", builtin.name);
            }
        }
    }

    #[test]
    fn mix_or_the_output_level_is_the_last_row_wherever_there_is_one() {
        for builtin in BUILTINS.iter().filter(|b| b.name != "drums" && b.name != "sampler" && b.name != "piano") {
            let rows = rows(builtin.name, &[]);
            if let Some(at) = rows.iter().position(|n| *n == "mix") {
                assert_eq!(at, rows.len() - 1, "{}: {rows:?}", builtin.name);
            }
        }
    }

    #[test]
    fn a_wah_has_a_row_for_its_mode_only_and_a_mono_utility_no_width() {
        assert_eq!(rows("wah", &[]), ["mode", "pedal", "range", "peak", "mix"]);
        assert_eq!(rows("wah", &[("mode", 1.0)]), ["mode", "sense", "speed", "range", "peak", "mix"]);
        assert_eq!(rows("wah", &[("mode", 2.0)]), ["mode", "note", "range", "peak", "mix"]);
        assert_eq!(rows("utility", &[]), ["gain", "width", "mono", "phase_left"]);
        assert_eq!(rows("utility", &[("mono", 1.0)]), ["gain", "mono", "phase_left"]);
        assert!(!rows("amp", &[("model", amp::CAPTURE as f64)]).contains(&"sag"));
    }

    #[test]
    fn a_head_goes_on_and_off_by_itself_and_one_always_plays() {
        let playing = |set: usize| move |_: &str| set as f64;
        let named = |set: Option<(&str, f64)>| set.map(|(_, v)| tape::HEAD_SETS[v as usize]);
        assert_eq!(lit("tape", "heads", &playing(4)), [true, false, true], "1 + 3");
        assert_eq!(named(pressed("tape", "heads", 1, &playing(4))), Some("1 + 2 + 3"));
        assert_eq!(named(pressed("tape", "heads", 0, &playing(4))), Some("3"));
        assert_eq!(pressed("tape", "heads", 2, &playing(2)), None);
    }
}
