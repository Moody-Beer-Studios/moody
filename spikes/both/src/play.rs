//! The devices: playback through the default output, opened on the first Space, and
//! capture from the default input, opened while a track is armed. Never opened by the
//! tests or the pictures. Everything here is thin on purpose: what can be tested is in
//! `rec.rs` and `audio.rs`.
//!
//! The output callback mixes the spans it was last handed: the window hands over `played()`
//! of every track whenever the project changes, and a new bank when a recording lands.

use crate::audio::{BAR, BEAT, Bank, render_into};
use crate::model::Span;
use crate::rec::{click_into, first_channel};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

pub struct Shared {
    pub spans: Arc<Vec<Span>>,
    pub bank: Arc<Bank>,
    /// The playhead, seconds.
    pub pos: f64,
    pub playing: bool,
    pub click: bool,
    /// Where bar lines are counted from, seconds.
    pub origin: f64,
    /// When the first buffer since playing started will be heard (host clock, ns), and
    /// the project time it starts at. Cleared on every start and jump.
    pub anchor: Option<(u128, f64)>,
}

pub struct Player {
    _stream: cpal::Stream,
    pub shared: Arc<Mutex<Shared>>,
    pub name: String,
}

impl Player {
    pub fn start(bank: Arc<Bank>) -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("no output device")?;
        let default = device.default_output_config().map_err(|e| e.to_string())?;
        if default.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("the output device wants {}, the spike only writes 32-bit float", default.sample_format()));
        }
        let config = default.config();
        let channels = config.channels as usize;
        let rate = config.sample_rate as f64;
        let shared = Arc::new(Mutex::new(Shared {
            spans: Arc::default(),
            bank,
            pos: 0.0,
            playing: false,
            click: false,
            origin: 0.0,
            anchor: None,
        }));
        let theirs = shared.clone();
        // Room for any buffer a device asks for, so that the callback does not allocate.
        let mut mono: Vec<f32> = Vec::with_capacity(1 << 15);
        let data = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
            out.fill(0.0);
            // A spike: the lock is held by the window for a few assignments at most.
            let Ok(mut s) = theirs.lock() else { return };
            if !s.playing {
                return;
            }
            if s.anchor.is_none() {
                s.anchor = Some((info.timestamp().playback.as_nanos(), s.pos));
            }
            let frames = out.len() / channels;
            mono.clear();
            mono.resize(frames, 0.0);
            render_into(&s.spans, &s.bank, rate, s.pos, &mut mono);
            if s.click {
                click_into(&mut mono, rate, s.pos, BEAT, (BAR / BEAT).round() as usize, s.origin);
            }
            s.pos += frames as f64 / rate;
            for (frame, m) in out.chunks_mut(channels).zip(&mono) {
                frame.fill(m.clamp(-1.0, 1.0));
            }
        };
        let stream = device.build_output_stream(config, data, |e| eprintln!("audio: {e}"), None).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into());
        Ok(Self { _stream: stream, shared, name })
    }
}

#[derive(Default)]
pub struct Captured {
    pub capturing: bool,
    /// When the first sample since capturing started was captured (host clock, ns).
    pub first: Option<u128>,
    /// The first channel, at the device's rate, since the window last took it.
    pub buf: Vec<f32>,
}

/// The default input device, open while a track is armed. It captures only between
/// `start` and `stop`; the window takes what came in every frame.
pub struct Input {
    _stream: cpal::Stream,
    shared: Arc<Mutex<Captured>>,
    pub rate: f64,
    pub name: String,
    spare: Vec<f32>,
}

/// Room for ten seconds at 48 kHz: the window takes the samples every frame, so the
/// callback does not allocate unless the window stalls that long.
const ROOM: usize = 480_000;

impl Input {
    pub fn open() -> Result<Self, String> {
        let device = cpal::default_host().default_input_device().ok_or("no input device")?;
        let default = device.default_input_config().map_err(|e| e.to_string())?;
        if default.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("the input device gives {}, the spike only reads 32-bit float", default.sample_format()));
        }
        let config = default.config();
        let channels = config.channels as usize;
        let rate = config.sample_rate as f64;
        let shared = Arc::new(Mutex::new(Captured { buf: Vec::with_capacity(ROOM), ..Default::default() }));
        let theirs = shared.clone();
        let data = move |data: &[f32], info: &cpal::InputCallbackInfo| {
            let Ok(mut s) = theirs.lock() else { return };
            if !s.capturing {
                return;
            }
            if s.first.is_none() {
                s.first = Some(info.timestamp().capture.as_nanos());
            }
            first_channel(data, channels, &mut s.buf);
        };
        let stream = device.build_input_stream(config, data, |e| eprintln!("input: {e}"), None).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into());
        Ok(Self { _stream: stream, shared, rate, name, spare: Vec::with_capacity(ROOM) })
    }

    pub fn start(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.capturing = true;
            s.first = None;
            s.buf.clear();
        }
    }

    /// What came in since the last call.
    pub fn take(&mut self) -> &[f32] {
        self.spare.clear();
        if let Ok(mut s) = self.shared.lock() {
            std::mem::swap(&mut s.buf, &mut self.spare);
        }
        &self.spare
    }

    /// Stops capturing; when the first sample was captured.
    pub fn stop(&mut self) -> Option<u128> {
        let mut s = self.shared.lock().ok()?;
        s.capturing = false;
        s.first
    }
}
