//! Recording. The input callback pushes samples into a ring; a worker thread writes them
//! to WAV files and works out where on the timeline they belong (ARCHITECTURE §7).
//!
//! Placement uses callback timestamps, not arrival times. The output callback reports
//! "the buffer handed over at time S starts at transport position P". A sound in that
//! buffer comes back in the input buffer handed over at S + round trip, so the first frame
//! of an input buffer handed over at T belongs at the position the output had at
//! T − round trip. The round trip is the two device latencies unless a measured one is
//! given; neither depends on the buffer size.

use crate::Error;
use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::Duration;

/// Sent by the output callback: the buffer handed over at `at_ns` starts at transport
/// position `pos`. `latency_ns` is the output device's own latency, without the buffer.
#[derive(Clone, Copy, Debug)]
pub struct Sync {
    pub at_ns: u64,
    pub latency_ns: u64,
    pub pos: f64,
    pub playing: bool,
}

/// One input buffer, as the worker hears of it.
struct Chunk {
    at_ns: u64,
    latency_ns: u64,
    frames: u32,
    /// Frames that were thrown away before this buffer because the ring was full.
    lost: u32,
}

/// The input callback's end: where captured audio goes in.
pub struct Feed {
    samples: rtrb::Producer<f32>,
    chunks: rtrb::Producer<Chunk>,
    channels: usize,
    lost: u32,
    peak: Arc<AtomicU32>,
}

impl Feed {
    /// Hands over one input buffer, taken by the device at `at_ns`. `latency_ns` is the
    /// input device's own latency, without the buffer. Real-time safe.
    pub fn push(&mut self, interleaved: &[f32], at_ns: u64, latency_ns: u64) {
        let frames = interleaved.len() / self.channels;
        let samples = &interleaved[..frames * self.channels];
        if self.samples.slots() < samples.len() || self.chunks.is_full() {
            self.lost = self.lost.saturating_add(frames as u32);
            return;
        }
        let mut peak = 0.0f32;
        for s in samples {
            peak = peak.max(s.abs());
            let _ = self.samples.push(*s);
        }
        let _ = self.chunks.push(Chunk { at_ns, latency_ns, frames: frames as u32, lost: std::mem::take(&mut self.lost) });
        let old = f32::from_bits(self.peak.load(Relaxed));
        self.peak.store(old.max(peak).to_bits(), Relaxed);
    }
}

/// A file to record: `count` input channels starting at `first` (counted from 0).
#[derive(Clone, Debug, PartialEq)]
pub struct TakeSpec {
    pub path: PathBuf,
    pub first: u16,
    pub count: u16,
}

/// A finished recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub path: PathBuf,
    pub rate: u32,
    pub channels: u16,
    pub frames: u64,
    /// The transport position of the first frame, when the transport ran while recording.
    pub start: Option<f64>,
    /// The round trip that was compensated for, seconds.
    pub round_trip: f64,
    /// Frames replaced by silence because the disk could not keep up.
    pub lost: u64,
}

enum Msg {
    Open { samples: rtrb::Consumer<f32>, chunks: rtrb::Consumer<Chunk>, rate: u32, channels: u16 },
    Close,
    Start { takes: Vec<TakeSpec>, round_trip: Option<f64> },
    Stop(mpsc::Sender<Vec<Result<Take, Error>>>),
}

struct Line {
    samples: rtrb::Consumer<f32>,
    chunks: rtrb::Consumer<Chunk>,
    rate: u32,
    channels: u16,
}

struct Writing {
    spec: TakeSpec,
    writer: Result<hound::WavWriter<BufWriter<File>>, Error>,
}

impl Writing {
    fn write(&mut self, samples: impl Iterator<Item = f32>) {
        let Ok(writer) = &mut self.writer else { return };
        for s in samples {
            if let Err(e) = writer.write_sample(s) {
                self.writer = Err(Error(format!("{}: {e}", self.spec.path.display())));
                return;
            }
        }
    }
}

/// One recording in progress.
struct Job {
    takes: Vec<Writing>,
    rate: u32,
    channels: u16,
    frames: u64,
    lost: u64,
    unflushed: u64,
    round_trip: Option<f64>,
    used_round_trip: f64,
    /// What each of the first buffers says the position of frame 0 is.
    estimates: Vec<f64>,
}

impl Job {
    fn new(takes: Vec<TakeSpec>, round_trip: Option<f64>, line: Option<&Line>) -> Self {
        let (rate, channels) = line.map_or((0, 0), |l| (l.rate, l.channels));
        let takes = takes
            .into_iter()
            .map(|spec| {
                let writer = if line.is_none() {
                    Err(Error("there is no audio input".into()))
                } else if spec.count == 0 || spec.first + spec.count > channels {
                    Err(Error(format!("the input has {channels} channels; there is no channel {}", spec.first + spec.count)))
                } else {
                    let wav = hound::WavSpec {
                        channels: spec.count,
                        sample_rate: rate,
                        bits_per_sample: 32,
                        sample_format: hound::SampleFormat::Float,
                    };
                    hound::WavWriter::create(&spec.path, wav).map_err(|e| Error(format!("{}: {e}", spec.path.display())))
                };
                Writing { spec, writer }
            })
            .collect();
        Self {
            takes,
            rate,
            channels,
            frames: 0,
            lost: 0,
            unflushed: 0,
            round_trip,
            used_round_trip: round_trip.unwrap_or(0.0),
            estimates: Vec::new(),
        }
    }

    fn write(&mut self, chunk: &Chunk, samples: &[f32], syncs: &VecDeque<Sync>) {
        if chunk.lost > 0 {
            // Keep later audio in its place.
            for take in &mut self.takes {
                let n = chunk.lost as usize * take.spec.count as usize;
                take.write(std::iter::repeat_n(0.0, n));
            }
            self.frames += chunk.lost as u64;
            self.lost += chunk.lost as u64;
        }
        if self.estimates.len() < 512 {
            let at = chunk.at_ns as f64;
            let target = |s: &Sync| at - self.round_trip.unwrap_or((s.latency_ns + chunk.latency_ns) as f64 / 1e9) * 1e9;
            let far = |s: &Sync| (s.at_ns as f64 - target(s)).abs();
            let nearest = syncs.iter().filter(|s| s.playing).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(s) = nearest.filter(|s| far(s) < 1e8) {
                self.used_round_trip = (at - target(s)) / 1e9;
                self.estimates.push(s.pos + (target(s) - s.at_ns as f64) / 1e9 - self.frames as f64 / self.rate as f64);
            }
        }
        let channels = self.channels as usize;
        for take in &mut self.takes {
            let (first, count) = (take.spec.first as usize, take.spec.count as usize);
            take.write(samples.chunks_exact(channels).flat_map(|frame| frame[first..first + count].iter().copied()));
        }
        self.frames += chunk.frames as u64;
        self.unflushed += chunk.frames as u64;
        // Bring the headers up to date about once a second, so a crash loses no more.
        if self.unflushed >= self.rate as u64 {
            self.unflushed = 0;
            for take in &mut self.takes {
                if let Ok(writer) = &mut take.writer
                    && let Err(e) = writer.flush()
                {
                    take.writer = Err(Error(format!("{}: {e}", take.spec.path.display())));
                }
            }
        }
    }

    fn finish(mut self) -> Vec<Result<Take, Error>> {
        self.estimates.sort_by(|a, b| a.total_cmp(b));
        let start = self.estimates.get(self.estimates.len() / 2).copied();
        let (rate, frames, lost, round_trip) = (self.rate, self.frames, self.lost, self.used_round_trip);
        let done = |take: Writing| {
            let Writing { spec, writer } = take;
            writer?.finalize().map_err(|e| Error(format!("{}: {e}", spec.path.display())))?;
            Ok(Take { path: spec.path, rate, channels: spec.count, frames, start, round_trip, lost })
        };
        self.takes.into_iter().map(done).collect()
    }
}

struct Worker {
    syncs: rtrb::Consumer<Sync>,
    recent: VecDeque<Sync>,
    line: Option<Line>,
    job: Option<Job>,
    scratch: Vec<f32>,
}

impl Worker {
    /// Moves everything that has arrived out of the rings.
    fn pump(&mut self) {
        while let Ok(sync) = self.syncs.pop() {
            if self.recent.len() == 512 {
                self.recent.pop_front();
            }
            self.recent.push_back(sync);
        }
        let Some(line) = &mut self.line else { return };
        while let Ok(chunk) = line.chunks.pop() {
            self.scratch.clear();
            // The samples of a buffer are pushed before its chunk, so they are all there.
            if let Ok(read) = line.samples.read_chunk(chunk.frames as usize * line.channels as usize) {
                let (a, b) = read.as_slices();
                self.scratch.extend_from_slice(a);
                self.scratch.extend_from_slice(b);
                read.commit_all();
            }
            // A recording does not carry on across a change of input format.
            if let Some(job) = self.job.as_mut().filter(|j| j.rate == line.rate && j.channels == line.channels) {
                job.write(&chunk, &self.scratch, &self.recent);
            }
        }
    }

    fn run(mut self, ctl: mpsc::Receiver<Msg>) {
        loop {
            // With no input open there is nothing to poll for.
            let msg = if self.line.is_some() {
                match ctl.recv_timeout(Duration::from_millis(5)) {
                    Ok(msg) => Some(msg),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match ctl.recv() {
                    Ok(msg) => Some(msg),
                    Err(_) => break,
                }
            };
            self.pump();
            match msg {
                Some(Msg::Open { samples, chunks, rate, channels }) => self.line = Some(Line { samples, chunks, rate, channels }),
                Some(Msg::Close) => self.line = None,
                Some(Msg::Start { takes, round_trip }) => self.job = Some(Job::new(takes, round_trip, self.line.as_ref())),
                Some(Msg::Stop(reply)) => {
                    let _ = reply.send(self.job.take().map(Job::finish).unwrap_or_default());
                }
                None => {}
            }
        }
        // The app is going away: leave whole files behind.
        if let Some(job) = self.job.take() {
            job.finish();
        }
    }
}

/// The handle to the worker thread.
pub struct Recorder {
    ctl: mpsc::Sender<Msg>,
    peak: Arc<AtomicU32>,
}

impl Recorder {
    /// Starts the worker. `syncs` is the processor's report of where the transport is
    /// (`Control::syncs`).
    pub fn spawn(syncs: rtrb::Consumer<Sync>) -> Self {
        let (ctl, inbox) = mpsc::channel();
        let worker = Worker { syncs, recent: VecDeque::new(), line: None, job: None, scratch: Vec::new() };
        std::thread::spawn(move || worker.run(inbox));
        Self { ctl, peak: Arc::new(AtomicU32::new(0)) }
    }

    /// Connects an input of this format; the feed goes to its callback. Replaces the
    /// input that was connected before.
    pub fn open(&self, rate: u32, channels: u16) -> Feed {
        let channels = channels.max(1);
        // Two seconds of room: the worker empties it every few milliseconds.
        let (sample_tx, samples) = rtrb::RingBuffer::new(rate as usize * channels as usize * 2);
        let (chunk_tx, chunks) = rtrb::RingBuffer::new(4096);
        let _ = self.ctl.send(Msg::Open { samples, chunks, rate, channels });
        Feed { samples: sample_tx, chunks: chunk_tx, channels: channels as usize, lost: 0, peak: self.peak.clone() }
    }

    pub fn close(&self) {
        let _ = self.ctl.send(Msg::Close);
    }

    /// Starts writing the input to these files. `round_trip` overrides the latency the
    /// devices report, in seconds.
    pub fn start(&self, takes: Vec<TakeSpec>, round_trip: Option<f64>) {
        let _ = self.ctl.send(Msg::Start { takes, round_trip });
    }

    /// Ends the recording and returns its files, in the order they were asked for.
    pub fn stop(&self) -> Vec<Result<Take, Error>> {
        let (reply, done) = mpsc::channel();
        let _ = self.ctl.send(Msg::Stop(reply));
        done.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
    }

    /// The input peak over all channels since the last call.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Relaxed))
    }
}
