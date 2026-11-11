//! M0 "sound" spike. See README.md.
//!
//!   cargo run --release -- play            interactive: the demo loop through the test plugin
//!   cargo run --release -- render out.wav  offline render
//!   cargo run --release -- latency         loopback measurement (plays noise bursts, records)
//!   cargo run --release -- info PATH       describe a CLAP plugin

use moody_sound_spike::clap_host::{builtin_path, Plugin};
use moody_sound_spike::device::{lag, pick_output, Output, Recorder, Stats, SyncPoint};
use moody_sound_spike::engine::{compile, render, Cmd, Control, Processor};
use moody_sound_spike::model::{self, Item, Project, Source, Track};
use moody_sound_spike::resample::Quality;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

// Debug builds abort if the audio callback allocates or frees (budget B-5).
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

type Res<T> = Result<T, Box<dyn Error>>;

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn num<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    opt(args, name).and_then(|v| v.parse().ok())
}

fn media_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("media")
}

fn load_plugin(args: &[String]) -> Res<Option<Plugin>> {
    let path = match opt(args, "--plugin").as_deref() {
        Some("none") => return Ok(None),
        Some(p) => PathBuf::from(p),
        None => builtin_path().ok_or("test plugin library not found next to the executable")?,
    };
    Ok(Some(Plugin::load(&path)?))
}

struct Session {
    host: cpal::Host,
    project: Project,
    control: Control,
    processor: Option<Processor>,
    output: Option<Output>,
    stats: Arc<Stats>,
    sync_rx: Option<rtrb::Consumer<SyncPoint>>,
    syncs: Vec<SyncPoint>,
    recorder: Option<Recorder>,
    want_rate: Option<u32>,
    seen: (String, u32),
    last_poll: Instant,
    retry_at: Option<Instant>,
    takes: usize,
    /// Input channel to record, counted from 0.
    in_channel: usize,
    /// Device buffer size to ask for, in frames; None leaves the device's own.
    buffer: Option<u32>,
}

impl Session {
    fn new(project: Project, plugin: Option<Plugin>, want_rate: Option<u32>) -> Res<Self> {
        // The first plan is a placeholder; `open` compiles the real one for the device rate.
        let (mut processor, control) = Processor::new(Arc::new(compile(&project, 48_000.0, Quality::Realtime)));
        if let Some(plugin) = plugin {
            println!("plugin: {}", plugin.describe());
            for p in &plugin.params {
                println!("  param {} \"{}\" {}..{} (default {})", p.id, p.name, p.min, p.max, p.default);
            }
            processor.set_fx(plugin)?;
        }
        Ok(Self {
            host: cpal::default_host(),
            project,
            control,
            processor: Some(processor),
            output: None,
            stats: Arc::new(Stats::default()),
            sync_rx: None,
            syncs: Vec::new(),
            recorder: None,
            want_rate,
            seen: (String::new(), 0),
            last_poll: Instant::now(),
            retry_at: None,
            takes: 0,
            in_channel: 0,
            buffer: None,
        })
    }

    fn rate(&self) -> u32 {
        self.output.as_ref().map(|o| o.rate).unwrap_or(0)
    }

    /// Finds the device, compiles the project for its rate, and starts the stream.
    fn open(&mut self) -> Res<()> {
        let (device, config) = pick_output(&self.host, self.want_rate, self.buffer)?;
        let mut processor = self.processor.take().ok_or("the processor did not come back from the audio thread")?;
        let was = processor.rate();
        let pos = processor.pos();
        let started = Instant::now();
        let plan = Arc::new(compile(&self.project, config.sample_rate as f64, Quality::Realtime));
        if let Err(e) = processor.reconfigure(plan) {
            self.processor = Some(processor);
            return Err(e.into());
        }
        let prepared = started.elapsed();
        let (sync_tx, sync_rx) = rtrb::RingBuffer::new(8192);
        self.stats.reset();
        self.stats.lost.store(false, Relaxed);
        match Output::start(&device, config, processor, sync_tx, self.stats.clone()) {
            Ok(output) => {
                println!(
                    "output: \"{}\" at {} Hz, {} ch (engine was at {} Hz; position kept at {:.3} s; re-prepared in {:.1} ms)",
                    output.name,
                    output.rate,
                    output.channels,
                    was,
                    pos,
                    prepared.as_secs_f64() * 1e3
                );
                self.output = Some(output);
                self.sync_rx = Some(sync_rx);
                self.seen = self.observe();
                Ok(())
            }
            Err((processor, e)) => {
                self.processor = processor;
                Err(e)
            }
        }
    }

    fn close(&mut self) {
        if let Some(output) = self.output.take() {
            self.processor = output.close();
        }
    }

    /// The default output device and its current rate, to notice changes made elsewhere.
    fn observe(&self) -> (String, u32) {
        use cpal::traits::{DeviceTrait, HostTrait};
        match self.host.default_output_device() {
            Some(d) => (d.id().map(|i| i.to_string()).unwrap_or_default(), d.default_output_config().map(|c| c.sample_rate()).unwrap_or(0)),
            None => (String::new(), 0),
        }
    }

    /// Housekeeping, ~50 times a second on the main thread.
    fn tick(&mut self) {
        self.control.collect_garbage();
        if let Some(rx) = self.sync_rx.as_mut() {
            while let Ok(s) = rx.pop() {
                if self.recorder.is_some() {
                    self.syncs.push(s);
                }
            }
        }
        if let Some(r) = self.recorder.as_mut() {
            r.pump();
        }
        if let Some(at) = self.retry_at {
            if Instant::now() >= at {
                self.retry_at = None;
                self.want_rate = None;
                if let Err(e) = self.open() {
                    println!("still no device ({e}); retrying");
                    self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                }
            }
            return;
        }
        if self.last_poll.elapsed() > Duration::from_millis(500) {
            self.last_poll = Instant::now();
            let now = self.observe();
            let lost = self.stats.lost.load(Relaxed);
            if lost || now != self.seen {
                println!("device changed ({} @ {} Hz → {} @ {} Hz{}); rebuilding", self.seen.0, self.seen.1, now.0, now.1, if lost { ", stream lost" } else { "" });
                self.close();
                self.retry_at = Some(Instant::now());
            }
        }
    }

    fn run_for(&mut self, d: Duration) {
        let until = Instant::now() + d;
        while Instant::now() < until {
            self.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn status(&self) -> String {
        let shared = &self.control.shared;
        let peak = shared.take_peak();
        format!(
            "{} at {:.2} s | {} Hz | peak {:.1} dBFS\n  {}",
            if shared.playing.load(Relaxed) { "playing" } else { "stopped" },
            shared.pos(),
            self.rate(),
            20.0 * peak.max(1e-6).log10(),
            self.stats.report(self.rate().max(1)),
        )
    }

    fn start_recording(&mut self) -> Res<()> {
        let recorder = Recorder::start(&self.host, self.in_channel, self.buffer)?;
        println!("recording from \"{}\" at {} Hz (type rec again to stop)", recorder.name, recorder.rate);
        self.syncs.clear();
        self.recorder = Some(recorder);
        Ok(())
    }

    /// Stops recording and returns the take with its timeline position.
    fn stop_recording(&mut self) -> Res<(Arc<Source>, f64, Recorder)> {
        self.run_for(Duration::from_millis(100));
        let mut recorder = self.recorder.take().ok_or("not recording")?;
        recorder.pump();
        let start = recorder.placement(&self.syncs).ok_or("the transport was not playing during the recording, so it cannot be placed")?;
        self.takes += 1;
        let source = Source::mono(&format!("take-{}", self.takes), recorder.rate, std::mem::take(&mut recorder.samples));
        Ok((source, start, recorder))
    }

    /// Adds a take to the project and swaps the new plan in while the engine runs.
    fn add_take(&mut self, source: Arc<Source>, start: f64) {
        let len = source.secs();
        self.project.tracks.push(Track { name: source.name.clone(), gain: 1.0, items: vec![Item { source, start, len, offset: 0.0, gain: 1.0 }] });
        let plan = Arc::new(compile(&self.project, self.rate() as f64, Quality::Realtime));
        self.control.send(Cmd::Plan(plan));
    }
}

fn play(args: &[String]) -> Res<()> {
    let copies = num::<usize>(args, "--tracks").map(|n| n.div_ceil(3)).unwrap_or(1);
    let project = model::demo(&media_dir(), 8, copies)?;
    println!("project: {} tracks, {:.0} s, sources at 44.1, 48 and 96 kHz", project.tracks.len(), project.end());
    let mut s = Session::new(project, load_plugin(args)?, num(args, "--rate"))?;
    s.in_channel = num::<usize>(args, "--input-channel").unwrap_or(1).max(1) - 1;
    s.buffer = num(args, "--buffer");
    s.control.send(Cmd::Gain(num(args, "--gain").unwrap_or(0.5)));
    s.control.send(Cmd::Loop(true));
    s.control.send(Cmd::Play);
    s.open()?;

    if let Some(secs) = num::<f64>(args, "--secs") {
        s.run_for(Duration::from_secs_f64(secs));
        println!("{}", s.status());
        s.close();
        return Ok(());
    }

    println!("commands: p (play/stop) | seek SECS | rate HZ | fx on|off | param ID VALUE | gain G | rec | Enter (status) | q");
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        s.tick();
        std::thread::sleep(Duration::from_millis(20));
        let line = match rx.try_recv() {
            Ok(line) => line,
            Err(mpsc::TryRecvError::Empty) => continue,
            Err(mpsc::TryRecvError::Disconnected) => break,
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => println!("{}", s.status()),
            ["q"] => break,
            ["p"] => {
                let playing = s.control.shared.playing.load(Relaxed);
                s.control.send(if playing { Cmd::Stop } else { Cmd::Play });
            }
            ["seek", t] => s.control.send(Cmd::Seek(t.parse().unwrap_or(0.0))),
            ["gain", g] => s.control.send(Cmd::Gain(g.parse().unwrap_or(0.5))),
            ["fx", on] => s.control.send(Cmd::FxOn(*on == "on")),
            ["param", id, value] => match (id.parse(), value.parse()) {
                (Ok(id), Ok(value)) => s.control.send(Cmd::Param(id, value)),
                _ => println!("param ID VALUE"),
            },
            ["rate", hz] => {
                s.close();
                s.want_rate = hz.parse().ok();
                if let Err(e) = s.open() {
                    println!("{e}; going back to the device's own rate");
                    s.want_rate = None;
                    s.open()?;
                }
            }
            ["rec"] if s.recorder.is_none() => {
                if let Err(e) = s.start_recording() {
                    println!("cannot record: {e}");
                }
            }
            ["rec"] => match s.stop_recording() {
                Ok((source, start, recorder)) => {
                    let path = media_dir().join(format!("{}.wav", source.name));
                    source.save_wav(&path)?;
                    println!(
                        "recorded {:.2} s at {} Hz → {} | placed at {:.4} s from timestamps | {} dropped chunks",
                        source.secs(),
                        source.rate,
                        path.display(),
                        start,
                        recorder.dropped.load(Relaxed)
                    );
                    s.add_take(source, start);
                }
                Err(e) => println!("{e}"),
            },
            _ => println!("?"),
        }
    }
    println!("{}", s.status());
    s.close();
    Ok(())
}

fn mono(interleaved: &[f32]) -> Vec<f32> {
    interleaved.chunks_exact(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

fn latency(args: &[String]) -> Res<()> {
    let secs = num(args, "--secs").unwrap_or(4.0);
    let project = model::clicks(secs);
    let mut s = Session::new(project.clone(), None, num(args, "--rate"))?;
    s.in_channel = num::<usize>(args, "--input-channel").unwrap_or(1).max(1) - 1;
    s.buffer = num(args, "--buffer");
    s.control.send(Cmd::Gain(num(args, "--gain").unwrap_or(0.5)));
    s.open()?;
    s.start_recording()?;
    s.run_for(Duration::from_millis(400));
    s.control.send(Cmd::Seek(0.0));
    s.control.send(Cmd::Play);
    s.run_for(Duration::from_secs_f64(secs + 0.6));
    let out_latency_ns = s.syncs.iter().map(|p| p.out_latency_ns as f64).sum::<f64>() / s.syncs.len().max(1) as f64;
    let out_buffer = s.stats.max_frames.load(Relaxed) as f64;
    let out_rate = s.rate().max(1) as f64;
    let (take, start, recorder) = s.stop_recording()?;
    s.close();

    let rate = take.rate;
    let reference = mono(&render(&project, rate, None, &[])?);
    let (raw_lag, confidence) = lag(&reference, &take.ch[0], rate, 1.5);
    let ms = |samples: f64| samples / rate as f64 * 1e3;
    // cpal's timestamps: playback = callback time + buffer + device latency, and
    // capture = callback time - buffer - device latency.
    let reported = (out_latency_ns + recorder.in_latency_ns() as f64) / 1e9 * rate as f64;
    let buffers = out_buffer * rate as f64 / out_rate + recorder.chunk_frames as f64;
    let device = reported - buffers;
    let residual = start * rate as f64 + raw_lag;
    let round_trip = reported + residual;
    println!("input \"{}\" at {} Hz, {} chunks, {} dropped", recorder.name, rate, recorder.chunks.len(), recorder.dropped.load(Relaxed));
    println!("buffers: out {} + in {} frames", out_buffer, recorder.chunk_frames);
    if confidence < 3.0 {
        println!("no clear match between what was played and what was recorded (confidence {confidence:.1}): is the input hearing the output, and is microphone access allowed?");
        return Ok(());
    }
    println!("measured round trip, output callback time to input callback time: {:.1} samples ({:.2} ms), confidence {:.0}", round_trip, ms(round_trip), confidence);
    println!("device-reported latency and safety offset, out + in:              {:.1} samples ({:.2} ms)", device, ms(device));
    println!("residual if compensating with the device-reported figure:         {:+.1} samples ({:+.2} ms)", round_trip - device, ms(round_trip - device));
    println!("residual with cpal's timestamps as given (adds both buffers):     {:+.1} samples ({:+.2} ms)", residual, ms(residual));
    Ok(())
}

fn render_cmd(args: &[String]) -> Res<()> {
    let out = args.first().ok_or("render OUT.wav [--rate HZ] [--plugin PATH|none] [--tracks N]")?;
    let rate = num(args, "--rate").unwrap_or(48_000);
    let copies = num::<usize>(args, "--tracks").map(|n| n.div_ceil(3)).unwrap_or(1);
    let project = model::demo(&media_dir(), 2, copies)?;
    let started = Instant::now();
    let audio = render(&project, rate, load_plugin(args)?, &[])?;
    let took = started.elapsed().as_secs_f64();
    let secs = audio.len() as f64 / 2.0 / rate as f64;
    Source { name: "render".into(), rate, ch: vec![audio.iter().step_by(2).copied().collect(), audio.iter().skip(1).step_by(2).copied().collect()] }.save_wav(Path::new(out))?;
    println!("{} tracks, {secs:.1} s at {rate} Hz with the offline resampler in {took:.2} s ({:.0}× real time) → {out}", project.tracks.len(), secs / took);
    Ok(())
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("play") => play(&args[1..]),
        Some("render") => render_cmd(&args[1..]),
        Some("latency") => latency(&args[1..]),
        Some("info") => {
            let mut plugin = Plugin::load(Path::new(args.get(1).ok_or("info PATH")?))?;
            plugin.activate(48_000.0)?;
            println!("{}", plugin.describe());
            for p in &plugin.params {
                println!("  param {} \"{}\" {}..{} (default {})", p.id, p.name, p.min, p.max, p.default);
            }
            Ok(())
        }
        _ => {
            println!("usage: moody-sound-spike play|render|latency|info  (see README.md)");
            Ok(())
        }
    }
}
