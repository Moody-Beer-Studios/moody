//! Playback through the default output device. Opened on the first Space, never by the
//! tests or the pictures. The callback mixes the spans it was last handed: the window
//! hands over `played()` of every track whenever the project changes.

use crate::audio::{Bank, render_into};
use crate::model::Span;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Shared {
    pub spans: Arc<Vec<Span>>,
    /// The playhead, seconds.
    pub pos: f64,
    pub playing: bool,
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
        let shared = Arc::new(Mutex::new(Shared::default()));
        let theirs = shared.clone();
        let mut mono: Vec<f32> = Vec::new();
        let data = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            out.fill(0.0);
            // A spike: the lock is held by the window for a few assignments at most.
            let Ok(mut s) = theirs.lock() else { return };
            if !s.playing {
                return;
            }
            let frames = out.len() / channels;
            mono.clear();
            mono.resize(frames, 0.0);
            render_into(&s.spans, &bank, rate, s.pos, &mut mono);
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
