//! The marks of what went wrong with a take, on its wave (`#takemarks`): each clipped peak on
//! its own in red, never wider than it was, with a tick on the take's upper edge that is found
//! zoomed out too. They take no press; a tip says what each is. Where a place is touched up
//! (`#touchup`) the wave is the take's own again, with a grey tick, and close in a dotted line of
//! what was recorded.

use super::wave::{bands, wave_gain};
use crate::app::{App, LiveWave};
use crate::kit::trouble::{self, TICK};
use crate::pointer::Pointer;
use eframe::egui::{Color32, Mesh, Pos2, Rect, pos2, vec2};
use moody_core::flaws::{self, Mark};
use moody_dsp::db_to_gain;
use moody_model::{Flaw, Item, SourceId, troubles};

/// Two ticks closer than this would read as one wide block: the later is left out.
const TICKS_APART: f32 = 6.0;
/// What of a mark's sides the pointer finds too.
const REACH: f32 = 5.0;
/// The outline around a place chosen in the list: the room in it and how thick it is.
const HOT_ROOM: f32 = 6.0;
const HOT_LINE: f32 = 1.5;
/// From this width on, what was recorded is drawn where a place is touched up.
const CLOSE: f64 = 6.0;

/// The take the marks are on.
struct On<'a> {
    /// All of it, the part its wave is in, and the columns of it on screen.
    r: Rect,
    held: Rect,
    span: (f32, f32),
    /// The time at its left edge.
    start: f64,
    channels: usize,
    rate: u32,
    /// Its colour, and whether that is the red of a recording.
    ground: Color32,
    recording: bool,
    source: Option<SourceId>,
    pointer: &'a Pointer,
}

impl App {
    /// The marks of `item`, drawn in `r` with its wave in `held`, over the waveforms.
    pub(crate) fn draw_marks(
        &self,
        mesh: &mut Mesh,
        item: &Item,
        (r, held): (Rect, Rect),
        span: (f32, f32),
        ground: Color32,
        pointer: &Pointer,
    ) {
        let marks = flaws::marks(self.session.project(), item);
        let Some(source) = item.source().and_then(|id| self.session.project().source(id)).filter(|_| !marks.is_empty()) else {
            return;
        };
        let (channels, rate) = (source.channels as usize, source.rate);
        let on =
            On { r, held, span, start: item.start, channels, rate, ground, recording: false, source: Some(source.id), pointer };
        let fades = self.fades_seen(item);
        let gain = db_to_gain(item.gain_db);
        self.paint_marks(mesh, &on, &marks, |m| {
            gain * wave_gain(item, &fades, (m.start - item.start).max(0.0), m.flaw.at as f64 / rate.max(1) as f64)
        });
        let close = |m: &&Mark| m.flaw.touched > 0 && (m.end - m.start) * self.pps >= CLOSE;
        marks.iter().filter(close).for_each(|m| self.draw_recorded(mesh, item, &on, &m.flaw));
    }

    /// What was recorded at `flaw`, over what it is touched up to.
    fn draw_recorded(&self, mesh: &mut Mesh, item: &Item, on: &On, flaw: &Flaw) {
        let (Some(audio), Some(offset)) = (item.source().and_then(|id| self.media.recorded(id)), item.offset()) else { return };
        let rate = on.rate.max(1) as f64;
        let fades = self.fades_seen(item);
        let (bands, band_h) = bands(on.held.height(), on.channels);
        let amp = (band_h * 0.5 - 1.0) * self.wave_zoom * db_to_gain(item.gain_db);
        for band in 0..bands {
            let channel = if flaw.kind.clipped() { flaw.channel as usize } else { band };
            if bands > 1 && channel != band {
                continue;
            }
            let Some(samples) = audio.channels.get(channel) else { continue };
            let cy = on.held.top() + band_h * (band as f32 + 0.5);
            let point = |n: usize| {
                let secs = n as f64 / rate;
                let local = item.warp.position(secs) - offset;
                let local = if item.reversed { item.len - local } else { local };
                let y = samples[n] * amp * wave_gain(item, &fades, local.clamp(0.0, item.len), secs);
                pos2(on.r.left() + (local * self.pps) as f32, cy - y.clamp(-band_h * 0.5, band_h * 0.5))
            };
            let (from, to) = ((flaw.at as usize).saturating_sub(1), (flaw.end() as usize + 1).min(samples.len()));
            let seen = |p: &Pos2| p.x >= on.span.0 && p.x <= on.span.1;
            let points: Vec<Pos2> = (from..to).map(point).filter(seen).collect();
            trouble::recorded(mesh, &self.theme, &points);
        }
    }

    /// The marks so far of a recording drawn in `r` from `from` to `until`, as they come.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_live_marks(
        &self,
        mesh: &mut Mesh,
        wave: &LiveWave,
        r: Rect,
        span: (f32, f32),
        (from, until): (f64, f64),
        ground: Color32,
        pointer: &Pointer,
    ) {
        let Some(start) = wave.start.filter(|_| !wave.flaws.is_empty()) else { return };
        let secs = |frame: u64| start + frame as f64 / wave.rate.max(1) as f64;
        let place = |flaw: &Flaw| {
            let (a, b) = (secs(flaw.at), secs(flaw.end()));
            (a >= from && a < until).then_some(Mark { start: a, end: b.min(until), flaw: *flaw })
        };
        let marks: Vec<Mark> = wave.flaws.iter().filter_map(place).collect();
        let recording = wave.ended().is_none();
        let (channels, rate) = (wave.channels.len(), wave.rate);
        let on = On { r, held: r, span, start: from, channels, rate, ground, recording, source: None, pointer };
        self.paint_marks(mesh, &on, &marks, |_| 1.0);
    }

    fn paint_marks(&self, mesh: &mut Mesh, on: &On, marks: &[Mark], gain: impl Fn(&Mark) -> f32) {
        let to_x = |t: f64| on.r.left() + ((t - on.start) * self.pps) as f32;
        let (bands, band_h) = bands(on.held.height(), on.channels);
        let middle = |band: usize| on.held.top() + band_h * (band as f32 + 0.5);
        let mut last = None;
        let (mut drawn, mut ticks) = (Vec::new(), Vec::new());
        let (mut ticked, mut was_touched) = (f32::NEG_INFINITY, false);
        for m in marks {
            let (x0, x1) = (to_x(m.start), to_x(m.end));
            if x1 < on.span.0 - REACH || x0 > on.span.1 + REACH {
                continue;
            }
            let (x0, x1) = (x0.max(on.span.0 - REACH), x1.min(on.span.1 + REACH));
            let (kind, channel, touched) = (m.flaw.kind, m.flaw.channel as usize, m.flaw.touched > 0);
            // Peaks that share a column are one.
            let at = (kind, channel, touched, x0.round() as i32, x1.round() as i32);
            if last.replace(at) == Some(at) {
                continue;
            }
            for band in 0..bands {
                if touched || kind.clipped() && bands > 1 && band != channel {
                    continue;
                }
                let limit = band_h * 0.5;
                let reach =
                    if kind.clipped() { ((limit - 1.0) * self.wave_zoom * gain(m)).clamp(2.0, limit) } else { limit - 1.0 };
                drawn.push(trouble::Mark { kind, x0, x1, mid: middle(band), reach });
            }
            let x = ((x0 + x1) * 0.5)
                .clamp(on.r.left() + TICK.x * 0.5, (on.r.right() - TICK.x * 0.5).max(on.r.left() + TICK.x * 0.5));
            // One that is not touched up is never left out for one that is.
            if x - ticked >= TICKS_APART || !kind.clipped() || was_touched && !touched {
                ticks.push((x, kind, touched));
                (ticked, was_touched) = (x, touched);
            }
        }
        if on.recording {
            drawn.iter().for_each(|m| m.paint_edge(mesh, on.ground));
        }
        drawn.iter().for_each(|m| m.paint(mesh, &self.theme, on.ground));
        ticks.iter().for_each(|(x, kind, touched)| trouble::tick(mesh, &self.theme, *x, on.r.top(), *kind, *touched));
        self.outline_hot(mesh, on, marks, &to_x);
        self.tip_of_mark(on, marks, &to_x);
    }

    /// Around the place chosen in the list, on the take.
    fn outline_hot(&self, mesh: &mut Mesh, on: &On, marks: &[Mark], to_x: &impl Fn(f64) -> f32) {
        let Some((_, from, to)) = self.hot_trouble().filter(|(source, ..)| on.source == Some(*source)) else { return };
        let of_it = |m: &&Mark| m.flaw.at >= from && m.flaw.end() <= to;
        let ends = marks.iter().filter(of_it).map(|m| (to_x(m.start), to_x(m.end)));
        let Some((x0, x1)) = ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { return };
        let r = Rect::from_x_y_ranges(x0 - HOT_ROOM..=x1 + HOT_ROOM, on.r.y_range());
        let (ink, w) = (self.theme.armed, HOT_LINE);
        for side in
            [r.with_max_y(r.top() + w), r.with_min_y(r.bottom() - w), r.with_max_x(r.left() + w), r.with_min_x(r.right() - w)]
        {
            mesh.add_colored_rect(side, ink);
        }
    }

    /// Under the pointer, what the place is; peaks that are counted as one are said as one.
    fn tip_of_mark(&self, on: &On, marks: &[Mark], to_x: &impl Fn(f64) -> f32) {
        let pointer = on.pointer;
        let Some(p) = pointer.over.filter(|p| on.r.contains(*p) && !pointer.down) else { return };
        let near = |m: &&Mark| p.x >= to_x(m.start) - REACH && p.x <= to_x(m.end) + REACH;
        let Some(under) = marks.iter().find(near) else { return };
        let all: Vec<Flaw> = marks.iter().map(|m| m.flaw).collect();
        let of_it = |t: &moody_model::Trouble| {
            t.kind.clipped() == under.flaw.kind.clipped()
                && t.touched == (under.flaw.touched > 0)
                && t.from <= under.flaw.at
                && t.to >= under.flaw.end()
        };
        let Some(place) = troubles(&all, on.rate).into_iter().find(of_it) else { return };
        let says = self.trouble_tip(&place, on.rate, under.start);
        let rect = Rect::from_min_max(
            pos2(to_x(under.start) - REACH, on.r.top()),
            pos2(to_x(under.end), on.r.bottom()) + vec2(REACH, 0.0),
        );
        self.tip(pointer, rect, says, "");
    }
}
