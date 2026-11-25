//! Moody's own pictures of its built-ins (DESIGN §11): above the rows of a built-in's
//! panel in the mixer, an EQ's curve with its bands' handles over the spectrum of what it
//! puts out, a compressor's curve and gain reduction, a limiter's, a reverb's decay, an
//! analyser's spectrum and a loudness meter's readings; and an EQ's thumbnail on a strip.
//! The rows stay the whole truth, where every value can be dragged or typed; these show
//! what the values mean and what the sound is doing. Nothing here changes any state: the
//! mixer takes the pointer, and asks here where things are.

use crate::mixer::db_text;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use moody_dsp::fx::{ParamDesc, Readout, Unit, analyser, compressor, eq, limiter, loudness, reverb};
use moody_dsp::spectrum::Spectrum;

/// How tall an EQ's thumbnail is on a strip.
pub(crate) const THUMB_H: f32 = 24.0;
/// How wide a built-in's panel is: those with a picture of frequencies want room.
pub(crate) fn panel_width(name: &str) -> f32 {
    match name {
        "eq" | "analyser" => 360.0,
        "compressor" | "loudness" => 236.0,
        "limiter" | "reverb" => 220.0,
        _ => 196.0,
    }
}

/// How tall a built-in's picture is in a panel of `height` below its head; 0 for none.
pub(crate) fn view_height(name: &str, height: f32) -> f32 {
    // A short zone takes from the picture before the rows: some of them stay in sight.
    match name {
        "eq" => (height - 100.0).clamp(96.0, 156.0),
        "compressor" => (height - 100.0).clamp(80.0, 128.0),
        "limiter" => 64.0,
        "reverb" => 72.0,
        // The analyser's spectrum takes what its three rows leave; the loudness meter has
        // no rows.
        "analyser" => (height - 3.0 * 34.0 - 16.0).max(120.0),
        "loudness" => height - 8.0,
        _ => 0.0,
    }
}

/// A parameter's value as a row shows it.
pub(crate) fn param_text(builtin: &str, desc: &ParamDesc, value: f64) -> String {
    // Filters that are out of the way at the end of their range say so.
    let off = match (builtin, desc.name) {
        ("compressor", "sidechain_hp") | ("reverb", "low_cut") => value <= desc.min + 0.5,
        ("reverb", "high_cut") => value >= desc.max - 0.5,
        _ => false,
    };
    if off {
        return "Off".into();
    }
    match desc.unit {
        // A knee is a width, not a gain: it has no sign.
        Unit::Db if desc.name == "knee" => format!("{value:.1} dB"),
        Unit::Db => format!("{} dB", db_text(value)),
        Unit::Percent => format!("{value:.0} %"),
        Unit::Toggle => if value >= 0.5 { "On" } else { "Off" }.into(),
        Unit::Hz => hz_text(value),
        Unit::Ms if value >= 1000.0 => format!("{:.2} s", value / 1000.0),
        Unit::Ms if value < 10.0 => format!("{value:.1} ms"),
        Unit::Ms => format!("{value:.0} ms"),
        Unit::Seconds => format!("{value:.1} s"),
        Unit::Ratio if value >= 10.0 => format!("{value:.0}:1"),
        Unit::Ratio => format!("{value:.1}:1"),
        Unit::Q => format!("{value:.2}"),
        Unit::DbPerOctave => format!("{value:.1} dB/oct"),
        Unit::Choice(names) => names.get(value.round().max(0.0) as usize).unwrap_or(&"?").to_string(),
    }
}

fn hz_text(hz: f64) -> String {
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

/// A value typed for `desc`: a number in its unit, or with another unit said ("1.2k",
/// "1.5 kHz", "1 s" for milliseconds, "4:1"), "on"/"off", or the start of a choice's name.
pub(crate) fn parse_value(desc: &ParamDesc, text: &str) -> Option<f64> {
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
            if let Some(n) = names.iter().position(|name| name.to_lowercase().starts_with(&text) && !text.is_empty()) {
                return Some(n as f64);
            }
            let n: f64 = text.parse().ok()?;
            return (n >= 0.0 && (n as usize) < names.len()).then_some(n.round());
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
        (Unit::Hz, "hz") => 1.0,
        (Unit::Ms, "s") => 1000.0,
        (Unit::Ms, "ms") => 1.0,
        (Unit::Seconds, "s") => 1.0,
        (Unit::Seconds, "ms") => 0.001,
        (Unit::Db, "db") | (Unit::Percent, "%") | (Unit::Ratio, ":1") | (Unit::DbPerOctave, "db/oct") => 1.0,
        _ => return None,
    };
    Some((number * scale).clamp(desc.min, desc.max))
}

/// An EQ's picture: frequency left to right on octaves, gain up, ±`SPAN` dB.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plot {
    pub rect: Rect,
}

const LOW_HZ: f64 = 20.0;
const HIGH_HZ: f64 = 20_000.0;
const SPAN_DB: f64 = 24.0;
/// The spectrum behind the curve runs from here to 0 dBFS, bottom to top.
const SPECTRUM_FLOOR: f32 = -96.0;

impl Plot {
    pub fn x(&self, freq: f64) -> f32 {
        let part = (freq.max(1.0) / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln();
        self.rect.left() + self.rect.width() * part as f32
    }

    pub fn freq(&self, x: f32) -> f64 {
        LOW_HZ * (HIGH_HZ / LOW_HZ).powf(((x - self.rect.left()) / self.rect.width()) as f64)
    }

    pub fn y(&self, db: f64) -> f32 {
        self.rect.center().y - (db / SPAN_DB) as f32 * self.rect.height() * 0.5
    }

    pub fn db(&self, y: f32) -> f64 {
        (self.rect.center().y - y) as f64 / (self.rect.height() * 0.5) as f64 * SPAN_DB
    }
}

/// The EQ's plot within its picture: room left for the scale's numbers below.
pub(crate) fn eq_plot(view: Rect) -> Plot {
    Plot { rect: Rect::from_min_max(view.min + vec2(2.0, 4.0), view.max - vec2(2.0, 14.0)) }
}

/// Where each band's handle is: at its frequency, and at its gain where it has one.
pub(crate) fn eq_handles(plot: &Plot, bands: &[eq::BandSettings]) -> Vec<Pos2> {
    bands
        .iter()
        .map(|b| {
            let db = if eq::has_gain(b.kind) { b.gain } else { 0.0 };
            pos2(plot.x(b.freq), plot.y(db.clamp(-SPAN_DB, SPAN_DB)))
        })
        .collect()
}

/// The band whose handle is under `p`: the nearest within reach, the later on top.
pub(crate) fn eq_band_at(plot: &Plot, bands: &[eq::BandSettings], p: Pos2) -> Option<usize> {
    let handles = eq_handles(plot, bands);
    let near = |b: &usize| (handles[*b] - p).length();
    (0..bands.len()).rev().filter(|b| near(b) <= 9.0).min_by(|a, b| near(a).total_cmp(&near(b)))
}

/// A band's handle: a dot in its colour with its number, a ring while the band is off. The
/// heading of the band's rows has one too, so that rows and handle are seen to belong.
pub(crate) fn band_dot(painter: &Painter, t: &Theme, at: Pos2, band: usize, on: bool, radius: f32) {
    let colour = band_colour(t, band);
    if on {
        painter.circle_filled(at, radius, colour);
    } else {
        painter.circle_filled(at, radius, t.bg);
        painter.circle_stroke(at, radius, Stroke::new(1.0, colour));
    }
    let number_ink = if on { t.bg } else { colour };
    painter.text(at, Align2::CENTER_CENTER, (band + 1).to_string(), FontId::proportional(9.0), number_ink);
}

/// A band's colour: the track palette's, in order.
pub(crate) fn band_colour(t: &Theme, band: usize) -> Color32 {
    let [r, g, b] = t.tracks[band % t.tracks.len()];
    Color32::from_rgb(r, g, b)
}

/// The curve of `bands` across `plot`, a point every two points.
fn curve(plot: &Plot, bands: &[eq::BandSettings], rate: f64) -> Vec<Pos2> {
    let (left, right) = (plot.rect.left(), plot.rect.right());
    let mut points = Vec::new();
    let mut x = left;
    while x <= right + 0.5 {
        let db = eq::response_db(bands, plot.freq(x), rate).clamp(-SPAN_DB * 1.4, SPAN_DB * 1.4);
        points.push(pos2(x.min(right), plot.y(db)));
        x += 2.0;
    }
    points
}

/// A spectrum as a filled shape from the foot of `rect`, with its peaks as a line.
#[allow(clippy::too_many_arguments)]
fn draw_spectrum(painter: &Painter, t: &Theme, rect: Rect, plot: &Plot, spectrum: &Spectrum, rate: f64, slope: f64, peaks: bool) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let y = |db: f32| {
        let part = ((db - SPECTRUM_FLOOR) / -SPECTRUM_FLOOR).clamp(0.0, 1.0);
        rect.bottom() - rect.height() * part
    };
    let step = 2.0;
    let mut tops = Vec::new();
    let mut peak_line = Vec::new();
    let mut x = rect.left();
    while x <= rect.right() {
        let (from, to) = (plot.freq(x - step * 0.5), plot.freq(x + step * 0.5));
        tops.push(pos2(x, y(Spectrum::level_between(&spectrum.db, from, to, rate, slope))));
        peak_line.push(pos2(x, y(Spectrum::level_between(&spectrum.peak, from, to, rate, slope))));
        x += step;
    }
    let fill = t.faint.gamma_multiply(0.45);
    // Thin columns: a convex polygon each, as egui fills only those well.
    for pair in tops.windows(2) {
        let quad = vec![pair[0], pair[1], pos2(pair[1].x, rect.bottom()), pos2(pair[0].x, rect.bottom())];
        painter.add(Shape::convex_polygon(quad, fill, Stroke::NONE));
    }
    painter.add(Shape::line(tops, Stroke::new(1.0, t.faint)));
    if peaks {
        painter.add(Shape::line(peak_line, Stroke::new(1.0, t.faint.gamma_multiply(0.6))));
    }
}

/// The frequency grid: a line at every decade and its multiples, numbers at a few.
fn frequency_grid(painter: &Painter, t: &Theme, plot: &Plot, labels_at: f32) {
    for decade in [10.0, 100.0, 1000.0, 10_000.0] {
        for m in 1..10 {
            let f = decade * m as f64;
            if !(LOW_HZ..=HIGH_HZ).contains(&f) {
                continue;
            }
            let x = plot.x(f);
            let ink = if m == 1 { t.line } else { t.line.gamma_multiply(0.5) };
            painter.line_segment([pos2(x, plot.rect.top()), pos2(x, plot.rect.bottom())], Stroke::new(1.0, ink));
        }
    }
    for (f, label) in [(50.0, "50"), (100.0, "100"), (500.0, "500"), (1000.0, "1k"), (5000.0, "5k"), (10_000.0, "10k")] {
        painter.text(pos2(plot.x(f), labels_at), Align2::CENTER_TOP, label, FontId::proportional(9.0), t.faint);
    }
}

/// The EQ: its curve and band handles over the spectrum of its output.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_eq(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    bands: &[eq::BandSettings],
    rate: f64,
    spectrum: Option<&Spectrum>,
    held: Option<usize>,
    bypassed: bool,
) {
    let plot = eq_plot(view);
    painter.rect_filled(plot.rect, 3.0, t.bg);
    if let Some(spectrum) = spectrum {
        draw_spectrum(painter, t, plot.rect, &plot, spectrum, rate, 4.5, false);
    }
    frequency_grid(painter, t, &plot, plot.rect.bottom() + 2.0);
    for db in [-18.0, -12.0, -6.0, 6.0, 12.0, 18.0] {
        let y = plot.y(db);
        painter
            .line_segment([pos2(plot.rect.left(), y), pos2(plot.rect.right(), y)], Stroke::new(1.0, t.line.gamma_multiply(0.5)));
        let label = if db > 0.0 { format!("+{db:.0}") } else { format!("{db:.0}").replace('-', "−") };
        painter.text(pos2(plot.rect.left() + 2.0, y), Align2::LEFT_CENTER, label, FontId::proportional(8.0), t.faint);
    }
    let zero = plot.y(0.0);
    painter.line_segment([pos2(plot.rect.left(), zero), pos2(plot.rect.right(), zero)], Stroke::new(1.0, t.line));
    let clip = painter.with_clip_rect(plot.rect.intersect(painter.clip_rect()));
    // Each band's own response, faint, then the whole curve.
    let shaped = |b: &eq::BandSettings| b.on && (!eq::has_gain(b.kind) || b.gain != 0.0);
    for (b, band) in bands.iter().enumerate().filter(|(_, b)| shaped(b)) {
        let one = curve(&plot, std::slice::from_ref(band), rate);
        clip.add(Shape::line(one, Stroke::new(1.0, band_colour(t, b).gamma_multiply(0.35))));
    }
    let ink = if bypassed { t.dim } else { t.text };
    clip.add(Shape::line(curve(&plot, bands, rate), Stroke::new(1.6, ink)));
    for (b, (at, band)) in eq_handles(&plot, bands).into_iter().zip(bands).enumerate() {
        let held = held == Some(b);
        let radius = if held { 7.0 } else { 6.0 };
        band_dot(painter, t, at, b, band.on, radius);
        if held {
            painter.circle_stroke(at, radius + 2.0, Stroke::new(1.5, t.accent));
        }
    }
    painter.rect_stroke(plot.rect, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
}

/// The thumbnail of a strip's first EQ, or a calm invitation to add one.
pub(crate) fn draw_eq_thumbnail(painter: &Painter, t: &Theme, rect: Rect, bands: Option<(&[eq::BandSettings], bool)>) {
    painter.rect_filled(rect, 3.0, t.meter_back);
    let plot = Plot { rect: rect.shrink2(vec2(2.0, 3.0)) };
    let zero = plot.y(0.0);
    match bands {
        Some((bands, bypassed)) => {
            painter.line_segment([pos2(plot.rect.left(), zero), pos2(plot.rect.right(), zero)], Stroke::new(1.0, t.line));
            let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
            let ink = if bypassed { t.faint } else { t.dim };
            clip.add(Shape::line(curve(&plot, bands, 48_000.0), Stroke::new(1.2, ink)));
        }
        None => {
            painter.text(rect.center(), Align2::CENTER_CENTER, "+ EQ", FontId::proportional(9.0), t.faint);
        }
    }
}

/// A gain reduction as a bar falling from 0 down a scale of `most` dB, with its number.
fn reduction_bar(painter: &Painter, t: &Theme, rect: Rect, reduction: f32, most: f32, vertical: bool) {
    painter.rect_filled(rect, 2.0, t.meter_back);
    let part = (-reduction / most).clamp(0.0, 1.0);
    let lit = if vertical {
        Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + rect.height() * part))
    } else {
        Rect::from_min_max(pos2(rect.right() - rect.width() * part, rect.top()), rect.max)
    };
    if part > 0.0 {
        painter.rect_filled(lit, 2.0, t.accent);
    }
}

fn reduction_text(reduction: f32) -> String {
    if reduction > -0.05 { "0.0 dB".into() } else { format!("{} dB", db_text(reduction as f64)) }
}

/// The compressor: its static curve with the detector's level as a dot on it, and the
/// gain reduction as a bar.
pub(crate) fn draw_compressor(painter: &Painter, t: &Theme, view: Rect, value: &dyn Fn(u32) -> f64, readout: Option<&Readout>) {
    let side = (view.height() - 16.0).min(view.width() - 60.0);
    let square = Rect::from_min_size(view.min + vec2(2.0, 2.0), vec2(side, side));
    painter.rect_filled(square, 3.0, t.bg);
    let low = -60.0;
    let to = |db: f64| ((db - low) / -low).clamp(0.0, 1.0) as f32;
    let at = |input: f64, output: f64| {
        pos2(square.left() + square.width() * to(input), square.bottom() - square.height() * to(output))
    };
    for db in [-48.0, -36.0, -24.0, -12.0] {
        let p = at(db, db);
        let faint = Stroke::new(1.0, t.line.gamma_multiply(0.5));
        painter.line_segment([pos2(p.x, square.top()), pos2(p.x, square.bottom())], faint);
        painter.line_segment([pos2(square.left(), p.y), pos2(square.right(), p.y)], faint);
    }
    painter.line_segment([at(low, low), at(0.0, 0.0)], Stroke::new(1.0, t.line));
    let (threshold, ratio, knee) = (value(compressor::THRESHOLD), value(compressor::RATIO), value(compressor::KNEE));
    let points: Vec<Pos2> = (0..=60)
        .map(|i| {
            let x = low + i as f64;
            at(x, compressor::curve(x, threshold, ratio, knee))
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(1.6, t.text)));
    let tp = at(threshold, threshold);
    painter.line_segment([pos2(tp.x, square.bottom() - 4.0), pos2(tp.x, square.bottom())], Stroke::new(1.5, t.accent));
    painter.rect_stroke(square, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
    painter.text(pos2(square.left(), square.bottom() + 2.0), Align2::LEFT_TOP, "−60", FontId::proportional(8.0), t.faint);
    painter.text(pos2(square.right(), square.bottom() + 2.0), Align2::RIGHT_TOP, "0 dB in", FontId::proportional(8.0), t.faint);

    let (reduction, input) = readout.map_or((0.0, -200.0), |r| (r.get(compressor::REDUCTION), r.get(compressor::INPUT)));
    if input > low as f32 {
        let x = input as f64;
        painter.circle_filled(at(x, compressor::curve(x, threshold, ratio, knee)), 3.5, t.accent);
    }
    let meter = Rect::from_min_max(pos2(square.right() + 14.0, square.top()), pos2(square.right() + 24.0, square.bottom()));
    reduction_bar(painter, t, meter, reduction, 24.0, true);
    for db in [0.0, -6.0, -12.0, -18.0, -24.0] {
        let y = meter.top() + meter.height() * (-db / 24.0) as f32;
        painter.text(
            pos2(meter.right() + 3.0, y),
            Align2::LEFT_CENTER,
            format!("{}", -db as i32),
            FontId::proportional(8.0),
            t.faint,
        );
    }
    painter.text(pos2(meter.center().x, square.bottom() + 2.0), Align2::CENTER_TOP, "GR", FontId::proportional(8.0), t.faint);
    painter.text(
        pos2(view.right() - 2.0, view.top() + 2.0),
        Align2::RIGHT_TOP,
        reduction_text(reduction),
        FontId::monospace(10.0),
        if reduction < -0.05 { t.accent } else { t.dim },
    );
}

/// The limiter: its gain reduction across, with its number.
pub(crate) fn draw_limiter(painter: &Painter, t: &Theme, view: Rect, readout: Option<&Readout>) {
    let reduction = readout.map_or(0.0, |r| r.get(limiter::REDUCTION));
    let bar = Rect::from_min_max(pos2(view.left() + 2.0, view.top() + 20.0), pos2(view.right() - 2.0, view.top() + 30.0));
    painter.text(
        pos2(view.left() + 2.0, view.top() + 9.0),
        Align2::LEFT_CENTER,
        "Gain reduction",
        FontId::proportional(10.0),
        t.dim,
    );
    painter.text(
        pos2(view.right() - 2.0, view.top() + 9.0),
        Align2::RIGHT_CENTER,
        reduction_text(reduction),
        FontId::monospace(10.0),
        if reduction < -0.05 { t.accent } else { t.dim },
    );
    reduction_bar(painter, t, bar, reduction, 24.0, false);
    for db in [0.0f32, -6.0, -12.0, -18.0, -24.0] {
        let x = bar.right() - bar.width() * (-db / 24.0);
        painter.line_segment([pos2(x, bar.bottom() + 1.0), pos2(x, bar.bottom() + 4.0)], Stroke::new(1.0, t.faint));
        let align = if db == 0.0 {
            Align2::RIGHT_TOP
        } else if db == -24.0 {
            Align2::LEFT_TOP
        } else {
            Align2::CENTER_TOP
        };
        painter.text(
            pos2(x, bar.bottom() + 5.0),
            align,
            format!("{}", db as i32).replace('-', "−"),
            FontId::proportional(8.0),
            t.faint,
        );
    }
}

/// The reverb's decay as a sketch: the level of lows and of highs falling over time, after
/// the pre-delay, on a dB scale where an exponential decay is a straight line.
pub(crate) fn draw_reverb(painter: &Painter, t: &Theme, view: Rect, value: &dyn Fn(u32) -> f64) {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 14.0));
    painter.rect_filled(area, 3.0, t.bg);
    let (decay, predelay, damping) = (value(reverb::DECAY), value(reverb::PREDELAY) / 1000.0, value(reverb::DAMPING));
    // Twice the longest decay there is room for: long ones run off the end, as they do.
    let span = (predelay + decay * 1.2).clamp(0.5, 24.0);
    let x = |secs: f64| area.left() + area.width() * (secs / span).min(1.0) as f32;
    let y = |db: f64| area.top() + area.height() * (-db / 60.0).clamp(0.0, 1.0) as f32;
    let highs = decay * (1.0 - 0.85 * damping / 100.0);
    for (rt, ink) in [(decay, t.text), (highs, t.dim)] {
        let points = vec![
            pos2(area.left(), y(-60.0)),
            pos2(x(predelay), y(-60.0)),
            pos2(x(predelay), y(0.0)),
            pos2(x(predelay + rt), y(-60.0)),
        ];
        painter.with_clip_rect(area).add(Shape::line(points, Stroke::new(1.4, ink)));
    }
    painter.rect_stroke(area, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let small = FontId::proportional(8.0);
    painter.text(pos2(area.left(), area.bottom() + 2.0), Align2::LEFT_TOP, "0", small.clone(), t.faint);
    painter.text(pos2(area.right(), area.bottom() + 2.0), Align2::RIGHT_TOP, format!("{span:.1} s"), small.clone(), t.faint);
    painter.text(pos2(area.right() - 4.0, area.top() + 4.0), Align2::RIGHT_TOP, "lows", small.clone(), t.text);
    painter.text(pos2(area.right() - 4.0, area.top() + 14.0), Align2::RIGHT_TOP, "highs", small, t.dim);
}

/// The analyser: its spectrum across the panel, on octaves, with its peaks held.
pub(crate) fn draw_analyser(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    spectrum: Option<&Spectrum>,
    rate: f64,
    value: &dyn Fn(u32) -> f64,
) {
    let plot = Plot { rect: Rect::from_min_max(view.min + vec2(2.0, 4.0), view.max - vec2(2.0, 14.0)) };
    painter.rect_filled(plot.rect, 3.0, t.bg);
    frequency_grid(painter, t, &plot, plot.rect.bottom() + 2.0);
    for db in [-24.0f32, -48.0, -72.0] {
        let y = plot.rect.bottom() - plot.rect.height() * ((db - SPECTRUM_FLOOR) / -SPECTRUM_FLOOR);
        painter
            .line_segment([pos2(plot.rect.left(), y), pos2(plot.rect.right(), y)], Stroke::new(1.0, t.line.gamma_multiply(0.5)));
        painter.text(
            pos2(plot.rect.left() + 2.0, y),
            Align2::LEFT_BOTTOM,
            format!("{db:.0}").replace('-', "−"),
            FontId::proportional(8.0),
            t.faint,
        );
    }
    if let Some(spectrum) = spectrum {
        let (slope, hold) = (value(analyser::SLOPE), value(analyser::PEAK_HOLD) >= 0.5);
        draw_spectrum(painter, t, plot.rect, &plot, spectrum, rate, slope, hold);
    }
    painter.rect_stroke(plot.rect, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
}

/// Where a loudness meter's Reset is.
pub fn loudness_reset(view: Rect) -> Rect {
    Rect::from_min_size(pos2(view.right() - 58.0, view.top() + 4.0), vec2(54.0, 18.0))
}

fn lufs_text(value: f32) -> String {
    // Rounded first, so that a hair under zero does not read as minus zero.
    let value = (value * 10.0).round() / 10.0 + 0.0;
    if loudness::measured(value) { format!("{value:.1}").replace('-', "−") } else { "—".into() }
}

/// The loudness meter: integrated loudness large, momentary and short-term as bars on a
/// scale with the −23 LUFS target marked, loudness range and true peak.
pub(crate) fn draw_loudness(painter: &Painter, t: &Theme, view: Rect, readout: Option<&Readout>) {
    let read = |at: usize| readout.map_or(f32::NEG_INFINITY, |r| r.get(at));
    let left = view.left() + 4.0;
    painter.text(pos2(left, view.top() + 12.0), Align2::LEFT_CENTER, "Integrated", FontId::proportional(10.0), t.dim);
    let reset = loudness_reset(view);
    crate::kit::button::text(painter, t, reset, "Reset", crate::kit::State::Rest, false);
    let big = painter.text(
        pos2(left, view.top() + 44.0),
        Align2::LEFT_CENTER,
        lufs_text(read(loudness::INTEGRATED)),
        FontId::monospace(30.0),
        t.text,
    );
    painter.text(pos2(big.right() + 6.0, big.bottom() - 6.0), Align2::LEFT_BOTTOM, "LUFS", FontId::proportional(11.0), t.dim);

    let (low, high) = (-60.0f32, 0.0f32);
    let bars = Rect::from_min_max(pos2(left, view.top() + 76.0), pos2(view.right() - 4.0, view.top() + 76.0));
    let x = |db: f32| bars.left() + bars.width() * ((db - low) / (high - low)).clamp(0.0, 1.0);
    let mut y = bars.top();
    for (label, at) in [("Momentary", loudness::MOMENTARY), ("Short-term", loudness::SHORT_TERM)] {
        let value = read(at);
        painter.text(pos2(left, y + 6.0), Align2::LEFT_CENTER, label, FontId::proportional(10.0), t.dim);
        painter.text(pos2(bars.right(), y + 6.0), Align2::RIGHT_CENTER, lufs_text(value), FontId::monospace(10.0), t.text);
        let bar = Rect::from_min_max(pos2(bars.left(), y + 15.0), pos2(bars.right(), y + 23.0));
        painter.rect_filled(bar, 2.0, t.meter_back);
        if loudness::measured(value) && value > low {
            let lit = Rect::from_min_max(bar.min, pos2(x(value), bar.bottom()));
            painter.rect_filled(lit, 2.0, if value > -14.0 { t.meter_hot } else { t.meter });
        }
        let target = x(-23.0);
        painter.line_segment([pos2(target, bar.top() - 2.0), pos2(target, bar.bottom() + 2.0)], Stroke::new(1.0, t.accent));
        y += 34.0;
    }
    for db in [-60.0f32, -40.0, -23.0, -10.0, 0.0] {
        let align = if db == low {
            Align2::LEFT_TOP
        } else if db == high {
            Align2::RIGHT_TOP
        } else {
            Align2::CENTER_TOP
        };
        painter.text(pos2(x(db), y - 9.0), align, format!("{db:.0}").replace('-', "−"), FontId::proportional(8.0), t.faint);
    }
    y += 12.0;
    let range = read(loudness::RANGE);
    let peak = read(loudness::TRUE_PEAK);
    let rows = [
        ("Loudness range", if loudness::measured(read(loudness::INTEGRATED)) { format!("{range:.1} LU") } else { "—".into() }),
        ("True peak", if loudness::measured(peak) { format!("{} dBTP", lufs_text(peak)) } else { "—".into() }),
    ];
    for (label, text) in rows {
        painter.text(pos2(left, y + 6.0), Align2::LEFT_CENTER, label, FontId::proportional(10.0), t.dim);
        let hot = label == "True peak" && peak > -1.0;
        painter.text(
            pos2(bars.right(), y + 6.0),
            Align2::RIGHT_CENTER,
            text,
            FontId::monospace(11.0),
            if hot { t.meter_hot } else { t.text },
        );
        y += 20.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_shown_in_their_units_and_read_back_as_typed() {
        let eq = moody_dsp::fx::builtin("eq").unwrap();
        let freq = eq.param("freq_1").unwrap();
        assert_eq!(param_text("eq", freq, 1234.0), "1.23 kHz");
        assert_eq!(param_text("eq", freq, 80.0), "80.0 Hz");
        assert_eq!(parse_value(freq, "1.5k"), Some(1500.0));
        assert_eq!(parse_value(freq, "2 kHz"), Some(2000.0));
        assert_eq!(parse_value(freq, "300"), Some(300.0));
        assert_eq!(parse_value(freq, "99999"), Some(20_000.0), "held to its range");
        assert_eq!(parse_value(freq, "loud"), None);
        let kind = eq.param("type_1").unwrap();
        assert_eq!(param_text("eq", kind, 3.0), "Bell");
        assert_eq!(parse_value(kind, "high s"), Some(4.0));
        let comp = moody_dsp::fx::builtin("compressor").unwrap();
        assert_eq!(parse_value(comp.param("release").unwrap(), "1.2 s"), Some(1200.0));
        assert_eq!(parse_value(comp.param("ratio").unwrap(), "4:1"), Some(4.0));
        assert_eq!(param_text("compressor", comp.param("ratio").unwrap(), 4.0), "4.0:1");
        assert_eq!(param_text("compressor", comp.param("sidechain_hp").unwrap(), 20.0), "Off");
        assert_eq!(parse_value(comp.param("threshold").unwrap(), "−12 dB"), Some(-12.0));
        assert_eq!(parse_value(comp.param("auto_makeup").unwrap(), "on"), Some(1.0));
    }

    #[test]
    fn the_eq_plot_maps_octaves_and_gain_both_ways() {
        let plot = Plot { rect: Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 100.0)) };
        assert_eq!(plot.x(20.0), 10.0);
        assert!((plot.x(20_000.0) - 310.0).abs() < 1e-3);
        assert!((plot.freq(plot.x(1234.0)) - 1234.0).abs() < 0.01);
        assert!((plot.db(plot.y(-7.5)) + 7.5).abs() < 1e-4);
        assert_eq!(plot.y(0.0), 70.0);
    }
}
