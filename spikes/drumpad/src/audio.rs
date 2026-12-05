//! Sound: synthesised drums, a loop that plays the pattern, and live recording into it.
//! Hits come in over a channel and play at the next buffer; the audio thread places a hit
//! recorded live by its own clock.

use crate::kit::Drum;
use crate::pattern::{Note, Pattern};
use crate::touch::Hit;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::TAU;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The transport and the pattern, shared with the window.
pub struct Seq {
    pub pattern: Pattern,
    pub playing: bool,
    pub recording: bool,
    pub metronome: bool,
    pub quantize: bool,
    pub bpm: f32,
    /// Where the loop is, in sixteenths.
    pub pos: f64,
    /// Set by the window to start from the top.
    pub rewind: bool,
}

impl Default for Seq {
    fn default() -> Self {
        Seq {
            pattern: Pattern::new(1),
            playing: false,
            recording: false,
            metronome: true,
            quantize: true,
            bpm: 100.0,
            pos: 0.0,
            rewind: false,
        }
    }
}

pub struct Audio {
    _stream: cpal::Stream,
    pub description: String,
}

/// Opens the default output. `small` asks for 128-frame buffers: the delay from touch to
/// sound is the point. A device that refuses them gets its own size.
pub fn start(seq: &'static Mutex<Seq>, small: bool) -> Result<(Audio, Sender<Hit>), String> {
    let (tx, rx) = channel();
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    let default = device.default_output_config().map_err(|e| e.to_string())?;
    if default.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("the output device wants {}, the spike only writes 32-bit float", default.sample_format()));
    }
    let mut config = default.config();
    if small {
        config.buffer_size = cpal::BufferSize::Fixed(128);
    }
    let rate = config.sample_rate as f32;
    let channels = config.channels as usize;
    let mut engine = Engine::new(rate, rx, seq);
    let data = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| engine.render(out, channels);
    let stream = device.build_output_stream(config, data, |e| eprintln!("audio: {e}"), None).map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let buffers =
        if small { format!("128-frame buffers ({:.1} ms)", 128.0 / rate * 1000.0) } else { "the device's own buffers".into() };
    Ok((Audio { _stream: stream, description: format!("{rate} Hz, {buffers}") }, tx))
}

struct Engine {
    rate: f32,
    hits: Receiver<Hit>,
    seq: &'static Mutex<Seq>,
    voices: Vec<Sound>,
    rng: u32,
    /// Hits recorded while the window held the lock, with where the loop was.
    waiting: Vec<(Hit, f64)>,
}

/// Rendered in slices this long: a note in the pattern starts at the slice it falls in.
const SLICE: usize = 32;

impl Engine {
    fn new(rate: f32, hits: Receiver<Hit>, seq: &'static Mutex<Seq>) -> Self {
        Engine { rate, hits, seq, voices: Vec::with_capacity(64), rng: 0x1234_5678, waiting: Vec::new() }
    }

    fn render(&mut self, out: &mut [f32], channels: usize) {
        let frames = out.len() / channels;
        let shared = self.seq;
        let mut seq = shared.try_lock().ok();
        let mut pos = seq.as_ref().map(|s| s.pos).unwrap_or(0.0);
        while let Ok(hit) = self.hits.try_recv() {
            self.play(Voice::Drum(hit.drum), hit.velocity);
            if seq.as_ref().is_some_and(|s| s.playing && s.recording) {
                self.waiting.push((hit, pos));
            }
        }
        let mut slices = Vec::new();
        if let Some(s) = seq.as_deref_mut() {
            if s.rewind {
                (s.pos, s.rewind) = (0.0, false);
                pos = 0.0;
            }
            let len = s.pattern.len() as f64;
            for (hit, at) in self.waiting.drain(..) {
                let q = if s.quantize { at.round() } else { at };
                // Rounded forward past where the loop is: it sounded now, so not again this pass.
                let skip = q > at;
                s.pattern.notes.push(Note { pos: q.rem_euclid(len), drum: hit.drum, velocity: hit.velocity, skip });
            }
            if s.playing {
                let per_sample = s.bpm as f64 / 60.0 * 4.0 / self.rate as f64;
                let mut frame = 0;
                while frame < frames {
                    let n = SLICE.min(frames - frame);
                    let (a, b) = (pos, pos + n as f64 * per_sample);
                    let inside = |p: f64| (p >= a && p < b) || (p + len >= a && p + len < b);
                    let mut start = Vec::new();
                    for note in s.pattern.notes.iter_mut() {
                        if inside(note.pos) {
                            if note.skip {
                                note.skip = false;
                            } else {
                                start.push((Voice::Drum(note.drum), note.velocity));
                            }
                        }
                    }
                    if s.metronome {
                        let beat = (a / 4.0).ceil() * 4.0;
                        if inside(beat) || inside(beat - len) {
                            let accent = (beat.rem_euclid(16.0)) < 0.5;
                            start.push((Voice::Click, if accent { 1.0 } else { 0.55 }));
                        }
                    }
                    slices.push((frame, start));
                    pos = b.rem_euclid(len);
                    frame += n;
                }
                s.pos = pos;
            }
        }
        drop(seq);
        // Render, starting each slice's notes at its start.
        let mut next = slices.into_iter().peekable();
        for frame in 0..frames {
            while next.peek().is_some_and(|(at, _)| *at == frame) {
                let (_, notes) = next.next().unwrap();
                for (kind, v) in notes {
                    self.play(kind, v);
                }
            }
            let mut sum = 0.0;
            let rate = self.rate;
            let rng = &mut self.rng;
            self.voices.retain_mut(|v| match v.next(rate, rng) {
                Some(s) => {
                    sum += s;
                    true
                }
                None => false,
            });
            let s = (sum * 0.6).tanh();
            for c in &mut out[frame * channels..(frame + 1) * channels] {
                *c = s;
            }
        }
    }

    fn play(&mut self, kind: Voice, velocity: f32) {
        if kind == Voice::Drum(Drum::ClosedHat) {
            // The closed hat chokes the open one.
            self.voices.retain(|v| v.kind != Voice::Drum(Drum::OpenHat));
        }
        if self.voices.len() >= 48 {
            self.voices.remove(0);
        }
        self.voices.push(Sound::new(kind, velocity));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Voice {
    Drum(Drum),
    Click,
}

struct Sound {
    kind: Voice,
    gain: f32,
    t: u32,
    phase: f32,
    hp: (f32, f32),
    bp: (f32, f32),
}

fn noise(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    (*rng as f32 / u32::MAX as f32) * 2.0 - 1.0
}

impl Sound {
    fn new(kind: Voice, velocity: f32) -> Self {
        Sound { kind, gain: velocity.clamp(0.0, 1.0).powf(1.3), t: 0, phase: 0.0, hp: (0.0, 0.0), bp: (0.0, 0.0) }
    }

    /// A one-pole high pass at `hz`.
    fn high(&mut self, x: f32, hz: f32, rate: f32) -> f32 {
        let a = 1.0 / (1.0 + TAU * hz / rate);
        let y = a * (self.hp.1 + x - self.hp.0);
        self.hp = (x, y);
        y
    }

    /// A state-variable band pass at `hz`.
    fn band(&mut self, x: f32, hz: f32, q: f32, rate: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * hz / rate).sin();
        let (mut low, mut band) = self.bp;
        low += f * band;
        let high = x - low - band / q;
        band += f * high;
        self.bp = (low, band);
        band
    }

    fn tone(&mut self, hz: f32, rate: f32) -> f32 {
        self.phase = (self.phase + hz / rate).fract();
        (self.phase * TAU).sin()
    }

    fn next(&mut self, rate: f32, rng: &mut u32) -> Option<f32> {
        let t = self.t as f32 / rate;
        self.t += 1;
        let e = |tau: f32| (-t / tau).exp();
        let (s, end) = match self.kind {
            Voice::Drum(Drum::Kick) => {
                let f = 45.0 + 120.0 * e(0.035);
                (self.tone(f, rate) * e(0.38) + noise(rng) * e(0.003) * 0.25, 1.2)
            }
            Voice::Drum(Drum::Snare) => {
                let body = self.tone(190.0, rate) * e(0.06) * 0.6;
                let n = noise(rng);
                (body + self.high(n, 1500.0, rate) * e(0.16) * 0.8, 0.6)
            }
            Voice::Drum(Drum::ClosedHat) => {
                let n = noise(rng);
                (self.high(n, 7000.0, rate) * e(0.04) * 0.6, 0.3)
            }
            Voice::Drum(Drum::OpenHat) => {
                let n = noise(rng);
                (self.high(n, 6500.0, rate) * e(0.35) * 0.5, 1.4)
            }
            Voice::Drum(Drum::Clap) => {
                let mut env = 0.0;
                for k in 0..3 {
                    let at = k as f32 * 0.011;
                    if t >= at {
                        env += (-(t - at) / 0.006).exp();
                    }
                }
                if t >= 0.033 {
                    env += (-(t - 0.033) / 0.17).exp() * 0.7;
                }
                let n = noise(rng);
                (self.band(n, 1100.0, 1.5, rate) * env * 1.6, 0.7)
            }
            Voice::Drum(Drum::TomLow) => {
                let f = 95.0 * (1.0 + 0.5 * e(0.05));
                (self.tone(f, rate) * e(0.32), 1.1)
            }
            Voice::Drum(Drum::TomHigh) => {
                let f = 145.0 * (1.0 + 0.5 * e(0.05));
                (self.tone(f, rate) * e(0.28), 1.0)
            }
            Voice::Drum(Drum::Crash) => {
                let n = noise(rng);
                (self.high(n, 4000.0, rate) * e(0.9) * 0.45, 3.0)
            }
            Voice::Click => (self.tone(1600.0, rate) * e(0.012) * 0.35, 0.08),
        };
        (t < end).then_some(s * self.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drum_sounds_and_dies_away() {
        let seq: &'static Mutex<Seq> = Box::leak(Box::new(Mutex::new(Seq::default())));
        for drum in Drum::ALL {
            let (tx, rx) = channel();
            let mut engine = Engine::new(48_000.0, rx, seq);
            tx.send(Hit { drum, velocity: 1.0 }).unwrap();
            let mut out = vec![0.0; 2 * 48_000 * 4];
            engine.render(&mut out, 2);
            let first = out[..2 * 4800].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let last = out[out.len() - 2 * 4800..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(out.iter().all(|s| s.is_finite()));
            assert!(first > 0.1, "{drum:?} peaks at {first}");
            assert!(last < 1e-3, "{drum:?} still sounds at {last}");
        }
    }

    #[test]
    fn a_hit_recorded_while_the_loop_plays_lands_on_the_nearest_sixteenth() {
        let seq: &'static Mutex<Seq> = Box::leak(Box::new(Mutex::new(Seq::default())));
        {
            let mut s = seq.lock().unwrap();
            (s.playing, s.recording, s.metronome, s.bpm) = (true, true, false, 120.0);
        }
        let (tx, rx) = channel();
        let mut engine = Engine::new(48_000.0, rx, seq);
        // 120 bpm: a sixteenth is 6000 frames. Play 2.9 sixteenths, then hit.
        let mut out = vec![0.0; 2 * 17_400];
        engine.render(&mut out, 2);
        tx.send(Hit { drum: Drum::Snare, velocity: 0.7 }).unwrap();
        let mut out = vec![0.0; 2 * 128];
        engine.render(&mut out, 2);
        let s = seq.lock().unwrap();
        assert_eq!(s.pattern.notes.len(), 1);
        assert_eq!(s.pattern.notes[0].pos, 3.0);
        assert!(s.pattern.notes[0].skip);
    }
}
