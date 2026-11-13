//! Waveforms, as they are and as they are being recorded, and the ticks of a click item.

use super::fades::curve;
use crate::app::{App, LiveWave};
use eframe::egui::{Color32, Mesh, Rect, pos2};
use moody_dsp::db_to_gain;
use moody_model::{Content, Envelope, Item};

/// Below this height a band of a multi-channel waveform is not readable.
const MIN_BAND_H: f32 = 12.0;

/// How many bands a waveform of `channels` channels is drawn in within a row `height` high,
/// and how high each is: one per channel, or one merged waveform over the full height for
/// a mono source or a row too low for readable bands.
fn bands(height: f32, channels: usize) -> (usize, f32) {
    if channels >= 2 && height / channels as f32 >= MIN_BAND_H { (channels, height / channels as f32) } else { (1, height) }
}

/// The clicks to draw when there is room for `room` of them: all if they fit, else the
/// beats, else the accents and bar starts, else the starts of every 2nd, 4th, 8th... bar,
/// so that something readable always shows. Whether what is left is all bar starts, which
/// are then drawn tall.
pub(super) fn thin_clicks(mut ticks: Vec<moody_model::Click>, room: usize) -> (Vec<moody_model::Click>, bool) {
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.beat);
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.accent || t.downbeat);
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.downbeat);
    let mut every = 2;
    while ticks.iter().filter(|t| t.bar % every == 0).count() > room.max(1) && every < 1 << 24 {
        every *= 2;
    }
    ticks.retain(|t| t.bar % every == 0);
    (ticks, true)
}

impl App {
    /// The waveform of an audio item drawn in `r`, between the screen columns `span`: one
    /// min/max column per point, emitted as a triangle strip into the frame's one mesh.
    /// A source with several channels gets a band of its own for each, one above the other.
    /// `outer` is the fades of the comp the item is in, when it shows a piece of one.
    pub(crate) fn draw_wave(
        &self,
        mesh: &mut Mesh,
        item: &Item,
        outer: Option<&Envelope>,
        r: Rect,
        span: (f32, f32),
        wave: Color32,
    ) {
        let Content::Audio { source, offset } = &item.content else { return };
        let (Some(audio), Some(peaks)) = (self.media.get(*source), self.peaks.get(source)) else { return };
        let (pps, x0, offset) = (self.pps, r.left(), *offset);
        let (bands, band_h) = bands(r.height(), peaks.channel_count());
        let gain = self.wave_zoom * db_to_gain(item.gain_db);
        let amp = (band_h * 0.5 - 1.0) * gain;
        let limit = band_h * 0.5;
        let col = 1.0 / pps;
        for band in 0..bands {
            let cy = r.top() + band_h * (band as f32 + 0.5);
            let base = mesh.vertices.len() as u32;
            let mut n = 0u32;
            let mut x = span.0;
            while x <= span.1 {
                let local = ((x - x0) as f64 / pps).max(0.0);
                let (t0, t1) = (offset + local, offset + local + col);
                let (lo, hi) = if bands > 1 {
                    peaks.range_channel(band, audio.rate, &audio.channels, t0, t1)
                } else {
                    peaks.range(audio.rate, &audio.channels, t0, t1)
                };
                let mut fade = 1.0;
                if local < item.fade_in.len {
                    fade *= curve(&item.fade_in, local / item.fade_in.len);
                }
                if item.len - local < item.fade_out.len {
                    fade *= curve(&item.fade_out, (item.len - local) / item.fade_out.len);
                }
                if let Some(outer) = outer {
                    fade *= outer.level(item.start + local) as f32;
                }
                let top = (hi * amp * fade).clamp(0.5, limit);
                let bottom = (-lo * amp * fade).clamp(0.5, limit);
                mesh.colored_vertex(pos2(x, cy - top), wave);
                mesh.colored_vertex(pos2(x, cy + bottom), wave);
                if n > 0 {
                    let i = base + n * 2;
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i + 1, i);
                }
                n += 1;
                x += 1.0;
            }
        }
    }

    /// The waveform of a recording so far in `r`, which begins at `from` seconds, one
    /// column a point and one band a channel as `draw_wave` does; stops where the bins do.
    pub(crate) fn draw_live_wave(&self, mesh: &mut Mesh, wave: &LiveWave, r: Rect, span: (f32, f32), ink: Color32, from: f64) {
        let x0 = r.left();
        let (bands, band_h) = bands(r.height(), wave.channels.len());
        let amp = (band_h * 0.5 - 1.0) * self.wave_zoom;
        let limit = band_h * 0.5;
        let col = 1.0 / self.pps;
        for band in 0..bands {
            let cy = r.top() + band_h * (band as f32 + 0.5);
            let base = mesh.vertices.len() as u32;
            let mut n = 0u32;
            let mut x = span.0;
            while x <= span.1 {
                let local = ((x - x0) as f64 / self.pps).max(0.0);
                let (t0, t1) = (from + local, from + local + col);
                let Some((lo, hi)) = wave.range((bands > 1).then_some(band), t0, t1) else { break };
                mesh.colored_vertex(pos2(x, cy - (hi * amp).clamp(0.5, limit)), ink);
                mesh.colored_vertex(pos2(x, cy + (-lo * amp).clamp(0.5, limit)), ink);
                if n > 0 {
                    let i = base + n * 2;
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i + 1, i);
                }
                n += 1;
                x += 1.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moody_model::{ClickPattern, TempoMap};

    fn ticks(subdivision: u32, seconds: f64) -> Vec<moody_model::Click> {
        ClickPattern { subdivision, ..Default::default() }.clicks(&TempoMap::default(), 0.0, seconds)
    }

    #[test]
    fn dense_clicks_are_thinned_to_beats_then_bar_starts_then_every_nth_bar() {
        // 120 bpm in 4/4: a beat is half a second, a bar two.
        let all = ticks(4, 64.0);
        assert_eq!(all.len(), 512);
        assert_eq!(thin_clicks(all.clone(), 512).0.len(), 512, "all of them when they fit");
        let (beats, tall) = thin_clicks(all.clone(), 130);
        assert_eq!((beats.len(), tall, beats.iter().all(|t| t.beat)), (128, false, true), "the subdivisions go first");
        let (bars, tall) = thin_clicks(all.clone(), 40);
        assert_eq!((bars.len(), tall, bars.iter().all(|t| t.downbeat)), (32, false, true), "then only the bar starts");
        let (some, tall) = thin_clicks(all.clone(), 8);
        let numbers: Vec<u32> = some.iter().map(|t| t.bar).collect();
        assert_eq!((numbers, tall), ([0, 4, 8, 12, 16, 20, 24, 28].to_vec(), true), "then every 4th bar");
        // However little room there is, something shows.
        assert_eq!(thin_clicks(all, 1).0.iter().map(|t| t.bar).collect::<Vec<_>>(), [0]);
    }
}
