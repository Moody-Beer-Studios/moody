//! A parameter's value in words, as Moody's rows, tables and typed values have it, and back:
//! beside the parameters themselves, so that whatever draws a built-in (the window, the site,
//! a page on the web) writes its values the same way.

use super::{ParamDesc, Unit};

impl ParamDesc {
    /// The value as a row shows it: "1.23 kHz", "4.0:1", "Off".
    pub fn text(&self, builtin: &str, value: f64) -> String {
        text(builtin, self, value)
    }

    /// Whether `value` puts a filter or a gate of a built-in out of the way, at the end of
    /// its range: its row says Off, and the site's tables.
    pub fn is_off(&self, builtin: &str, value: f64) -> bool {
        is_off(builtin, self, value)
    }

    /// A value typed for it: a number in its unit, or with another unit said ("1.2k",
    /// "1.5 kHz", "1 s" for milliseconds, "4:1"), "on"/"off", or the start of a choice's
    /// name. Held to its range.
    pub fn parse(&self, text: &str) -> Option<f64> {
        parse(self, text)
    }
}

/// A gain with its sign and a true minus, "0.0" at unity: "+2.5", "−3.0".
pub fn db_text(db: f64) -> String {
    if db.abs() < 0.05 { "0.0".into() } else { format!("{db:+.1}").replace('-', "−") }
}

/// The names of the twelve notes from C, with sharps.
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A note's name with its octave, as C4 is middle C: "F#3".
pub fn note_name(pitch: u8) -> String {
    format!("{}{}", NOTE_NAMES[(pitch % 12) as usize], pitch as i32 / 12 - 1)
}

pub(super) fn is_off(builtin: &str, desc: &ParamDesc, value: f64) -> bool {
    // A pedal board's node's value is named `n3.low_cut`: it reads as its own.
    let short = desc.name.split_once('.').map_or(desc.name, |(_, n)| n);
    match (builtin, short) {
        ("compressor", "sidechain_hp")
        | ("reverb" | "shimmer" | "plate" | "spring" | "gated" | "reverse" | "convolution", "low_cut")
        | ("delay" | "pitch_delay" | "reverse_delay" | "multi_tap", "low_cut")
        | ("gate", "key_hp")
        | ("fuzz", "gate")
        | ("cab", "low_cut") => value <= desc.min + 0.5,
        ("reverb" | "shimmer" | "spring" | "gated" | "reverse" | "convolution", "high_cut")
        | ("delay" | "pitch_delay" | "reverse_delay" | "multi_tap", "high_cut")
        | ("gate", "key_lp")
        | ("cab", "high_cut") => value >= desc.max - 0.5,
        _ => false,
    }
}

pub(super) fn text(builtin: &str, desc: &ParamDesc, value: f64) -> String {
    let short = desc.name.split_once('.').map_or(desc.name, |(_, n)| n);
    if is_off(builtin, desc, value) {
        return "Off".into();
    }
    match desc.unit {
        // A knee is a width, not a gain: it has no sign.
        Unit::Db if short == "knee" || short == "hysteresis" => format!("{value:.1} dB"),
        // A gate closed all the way is silent.
        Unit::Db if builtin == "gate" && short == "range" && value <= desc.min + 0.05 => "−∞ dB".into(),
        Unit::Db => format!("{} dB", db_text(value)),
        Unit::Percent => format!("{value:.0} %").replace('-', "−"),
        Unit::Toggle => if value >= 0.5 { "On" } else { "Off" }.into(),
        // Grains, not a pitch.
        Unit::Hz if builtin == "cloud" && short == "density" => format!("{value:.0} /s"),
        Unit::Hz => hz_text(value),
        Unit::Ms if value >= 1000.0 => format!("{:.2} s", value / 1000.0),
        Unit::Ms if value < 10.0 => format!("{value:.1} ms"),
        Unit::Ms => format!("{value:.0} ms"),
        Unit::Seconds => format!("{value:.1} s"),
        Unit::Ratio if value >= 10.0 => format!("{value:.0}:1"),
        Unit::Ratio => format!("{value:.1}:1"),
        Unit::Q => format!("{value:.2}"),
        Unit::DbPerOctave => format!("{value:.1} dB/oct"),
        // Whole semitones as such, a fine tuning with its cents.
        Unit::Semitones if (value - value.round()).abs() < 0.005 => format!("{:+.0} st", value.round()).replace('-', "−"),
        Unit::Semitones => format!("{value:+.2} st").replace('-', "−"),
        Unit::Choice(names) => names.get(value.round().max(0.0) as usize).unwrap_or(&"?").to_string(),
        Unit::Note => note_name(value.round().clamp(0.0, 127.0) as u8),
    }
}

/// The key a note's name ("c4", "f#2", "bb1") says, as MIDI numbers it (middle C is C4).
pub fn note_of(text: &str) -> Option<u8> {
    let text = text.trim().to_lowercase().replace('♯', "#").replace('♭', "b");
    let mut chars = text.chars().peekable();
    let base = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let shift = match chars.peek() {
        Some('#') => {
            chars.next();
            1
        }
        Some('b') => {
            chars.next();
            -1
        }
        _ => 0,
    };
    let octave: i32 = chars.collect::<String>().parse().ok()?;
    u8::try_from((octave + 1) * 12 + base + shift).ok().filter(|n| *n <= 127)
}

/// A frequency as Moody writes it: "80.0 Hz", "1.23 kHz".
pub fn hz_text(hz: f64) -> String {
    if hz >= 10_000.0 {
        format!("{:.1} kHz", hz / 1000.0)
    } else if hz >= 1000.0 {
        format!("{:.2} kHz", hz / 1000.0)
    } else if hz >= 100.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.1} Hz")
    }
}

pub(super) fn parse(desc: &ParamDesc, text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase().replace('−', "-");
    match desc.unit {
        Unit::Toggle => {
            return match text.as_str() {
                "on" | "1" | "yes" => Some(1.0),
                "off" | "0" | "no" => Some(0.0),
                _ => None,
            };
        }
        Unit::Choice(names) => {
            // A note value may be said in words ("1/8 dotted", "1/16 triplet") and without
            // its space; one said whole is taken before one it starts ("1/8" is not "1/8 T").
            let plain = |name: &str| name.to_lowercase().replace("dotted", "d").replace("triplet", "t").replace(' ', "");
            let typed = plain(&text);
            if let Some(n) = names.iter().position(|name| plain(name) == typed) {
                return Some(n as f64);
            }
            if let Some(n) = names.iter().position(|name| plain(name).starts_with(&typed) && !typed.is_empty()) {
                return Some(n as f64);
            }
            let n: f64 = text.parse().ok()?;
            return (n >= 0.0 && (n as usize) < names.len()).then_some(n.round());
        }
        // A key by its name ("C3", "f#2") or its number.
        Unit::Note => {
            if let Ok(n) = text.parse::<f64>() {
                return Some(n.round().clamp(desc.min, desc.max));
            }
            return note_of(&text).map(|n| (n as f64).clamp(desc.min, desc.max));
        }
        _ => {}
    }
    if (desc.unit == Unit::Db && (text == "-inf" || text == "-∞")) || text == "off" {
        return Some(desc.min);
    }
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(text.len());
    let (number, unit) = text.split_at(end);
    let number: f64 = number.parse().ok()?;
    let unit = unit.trim().trim_end_matches(":1");
    let scale = match (desc.unit, unit) {
        (_, "") => 1.0,
        (Unit::Hz, "k" | "khz") => 1000.0,
        (Unit::Hz, "hz" | "/s") => 1.0,
        (Unit::Ms, "s") => 1000.0,
        (Unit::Ms, "ms") => 1.0,
        (Unit::Seconds, "s") => 1.0,
        (Unit::Seconds, "ms") => 0.001,
        (Unit::Db, "db") | (Unit::Percent, "%") | (Unit::Ratio, ":1") | (Unit::DbPerOctave, "db/oct") => 1.0,
        (Unit::Semitones, "st") => 1.0,
        _ => return None,
    };
    Some((number * scale).clamp(desc.min, desc.max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_shown_in_their_units_and_read_back_as_typed() {
        let eq = crate::fx::builtin("eq").unwrap();
        let freq = eq.param("freq_1").unwrap();
        assert_eq!(freq.text("eq", 1234.0), "1.23 kHz");
        assert_eq!(freq.text("eq", 80.0), "80.0 Hz");
        assert_eq!(freq.parse("1.5k"), Some(1500.0));
        assert_eq!(freq.parse("2 kHz"), Some(2000.0));
        assert_eq!(freq.parse("300"), Some(300.0));
        assert_eq!(freq.parse("99999"), Some(20_000.0), "held to its range");
        assert_eq!(freq.parse("loud"), None);
        let kind = eq.param("type_1").unwrap();
        assert_eq!(kind.text("eq", 3.0), "Bell");
        assert_eq!(kind.parse("high s"), Some(4.0));
        let comp = crate::fx::builtin("compressor").unwrap();
        assert_eq!(comp.param("release").unwrap().parse("1.2 s"), Some(1200.0));
        assert_eq!(comp.param("ratio").unwrap().parse("4:1"), Some(4.0));
        assert_eq!(comp.param("ratio").unwrap().text("compressor", 4.0), "4.0:1");
        assert_eq!(comp.param("sidechain_hp").unwrap().text("compressor", 20.0), "Off");
        assert_eq!(comp.param("threshold").unwrap().parse("−12 dB"), Some(-12.0));
        assert_eq!(comp.param("auto_makeup").unwrap().parse("on"), Some(1.0));
        let delay = crate::fx::builtin("delay").unwrap();
        let note = delay.param("note").unwrap();
        assert_eq!(note.parse("1/8"), Some(6.0), "whole before a start");
        assert_eq!(note.parse("1/8 dotted"), Some(7.0));
        assert_eq!(note.parse("1/16t"), Some(2.0));
        assert_eq!(delay.param("low_cut").unwrap().text("delay", 20.0), "Off");
        let gate = crate::fx::builtin("gate").unwrap();
        assert_eq!(gate.param("range").unwrap().text("gate", -80.0), "−∞ dB");
        assert_eq!(gate.param("hysteresis").unwrap().text("gate", 4.0), "4.0 dB");
        assert_eq!(gate.param("key_lp").unwrap().text("gate", 20_000.0), "Off");
    }

    #[test]
    fn a_note_is_named_with_its_octave_and_read_back() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(54), "F#3");
        assert_eq!(note_of("f#3"), Some(54));
        assert_eq!(note_of("Bb1"), Some(34));
        assert_eq!((0..=127).map(|n| note_of(&note_name(n))).collect::<Vec<_>>(), (0..=127).map(Some).collect::<Vec<_>>());
    }
}
