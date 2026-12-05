//! From fingers on the trackpad to hits. Two sources feed it frames of fingers:
//!
//! - **Private**: Apple's private MultitouchSupport framework. Every finger's position and
//!   its contact (size, a "pressure" field, density, the ellipse's axes), about 100 times a
//!   second, whether or not the trackpad is pressed down, and with no view under the pointer.
//! - **AppKit**: the public way. `NSTouch` gives every finger's position but nothing about how
//!   hard it lands; force comes only from `NSEvent` pressure, during a physical click, one
//!   value for the whole trackpad.
//!
//! Both are always listened to; the one chosen in the window makes hits, the other is only
//! counted, so the window can say what each sees.

use crate::kit::{Drum, Layout};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    Private,
    AppKit,
}

/// What the private framework says about one contact. Field names follow the reverse
/// engineered headers; what each means is part of what the spike is to find out.
#[derive(Clone, Copy, Default, Debug)]
pub struct Metrics {
    pub size: f32,
    pub pressure: f32,
    pub density: f32,
    pub major: f32,
    pub minor: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Metric {
    Size,
    Pressure,
    Density,
    Major,
}

impl Metric {
    pub const ALL: [Metric; 4] = [Metric::Size, Metric::Pressure, Metric::Density, Metric::Major];
    pub fn name(self) -> &'static str {
        match self {
            Metric::Size => "size",
            Metric::Pressure => "pressure",
            Metric::Density => "density",
            Metric::Major => "major axis",
        }
    }
    pub fn of(self, m: &Metrics) -> f32 {
        match self {
            Metric::Size => m.size,
            Metric::Pressure => m.pressure,
            Metric::Density => m.density,
            Metric::Major => m.major,
        }
    }
}

/// One finger in a frame. `id` is the source's own, stable while the finger stays down.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub metrics: Option<Metrics>,
}

/// Where a hit's loudness comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Velocity {
    /// Every touch at the same loudness, the moment the finger lands.
    Fixed,
    /// The peak of a private metric over the first milliseconds of the contact.
    Contact(Metric),
    /// A physical click: fires at the click, loudness from the click's pressure.
    Click,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub drum: Drum,
    pub velocity: f32,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub source: Source,
    pub velocity: Velocity,
    pub layout: Layout,
    /// How long a contact is watched before it fires (Contact and Click).
    pub window_ms: f32,
    pub fixed: f32,
    /// The metric's range that maps to soft..loud; learnt from the last hits when `auto`.
    pub lo: f32,
    pub hi: f32,
    pub auto: bool,
    pub curve: f32,
    pub flip_y: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            source: Source::Private,
            velocity: Velocity::Contact(Metric::Size),
            layout: Layout::Eight,
            window_ms: 12.0,
            fixed: 0.8,
            lo: 0.0,
            hi: 1.0,
            auto: true,
            curve: 1.0,
            flip_y: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Finger {
    pub source: Source,
    pub x: f32,
    pub y: f32,
    pub drum: Drum,
    pub metrics: Option<Metrics>,
    pub began: Instant,
    pub peak: f32,
    pub fired: bool,
}

/// A hit as the window lists it, with what it was made from.
#[derive(Clone, Debug)]
pub struct Logged {
    pub drum: Drum,
    pub velocity: f32,
    pub raw: Option<f32>,
    pub how: String,
}

/// A click waiting for its window to close.
struct Pressing {
    at: Instant,
    drums: Vec<Drum>,
    peak: f32,
    deep: bool,
}

pub struct Pads {
    pub settings: Settings,
    pub fingers: HashMap<(Source, u64), Finger>,
    pub log: Vec<Logged>,
    /// Hits for the window (step input) since it last looked.
    pub fresh: Vec<Hit>,
    /// The peaks of the last contacts, for the learnt range.
    pub peaks: Vec<f32>,
    pub frames: HashMap<Source, u64>,
    pub clicks: u64,
    pub pressure: (i64, f32),
    pub focused: bool,
    pub notes: Vec<String>,
    pressing: Option<Pressing>,
    audio: Option<Sender<Hit>>,
    repaint: Option<eframe::egui::Context>,
}

pub static PADS: LazyLock<Mutex<Pads>> = LazyLock::new(|| {
    Mutex::new(Pads {
        settings: Settings::default(),
        fingers: HashMap::new(),
        log: Vec::new(),
        fresh: Vec::new(),
        peaks: Vec::new(),
        frames: HashMap::new(),
        clicks: 0,
        pressure: (0, 0.0),
        focused: true,
        notes: Vec::new(),
        pressing: None,
        audio: None,
        repaint: None,
    })
});

pub fn pads() -> std::sync::MutexGuard<'static, Pads> {
    PADS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn connect(audio: Option<Sender<Hit>>, repaint: eframe::egui::Context) {
    let mut p = pads();
    p.audio = audio;
    p.repaint = Some(repaint);
}

/// A note for the status line, once.
pub fn note(text: impl Into<String>) {
    let text = text.into();
    eprintln!("drumpad: {text}");
    pads().notes.push(text);
}

/// A source's whole frame: every finger down now. A finger not seen before has landed; one
/// missing has lifted. `group` is the trackpad, for a source that reports each apart: its
/// number is in the top half of each id, and a frame lifts only that trackpad's fingers.
pub fn frame(source: Source, group: Option<u32>, contacts: &[Contact]) {
    let mut p = pads();
    *p.frames.entry(source).or_default() += 1;
    if !p.focused || source != p.settings.source {
        p.fingers.retain(|(s, _), _| *s != source);
        return;
    }
    let now = Instant::now();
    let s = p.settings.clone();
    // Lifted: one still waiting fires with what it had.
    let mine = |id: u64| group.is_none_or(|g| (id >> 32) as u32 == g);
    let gone: Vec<_> = p
        .fingers
        .keys()
        .filter(|(src, id)| *src == source && mine(*id) && !contacts.iter().any(|c| c.id == *id))
        .copied()
        .collect();
    for key in gone {
        let f = p.fingers.remove(&key).unwrap();
        if !f.fired && matches!(s.velocity, Velocity::Contact(_)) {
            p.fire_contact(&f, "lifted early");
        }
    }
    for c in contacts {
        let y = if s.flip_y { 1.0 - c.y } else { c.y };
        let value = match (s.velocity, &c.metrics) {
            (Velocity::Contact(m), Some(metrics)) => m.of(metrics),
            _ => 0.0,
        };
        match p.fingers.get_mut(&(source, c.id)) {
            Some(f) => {
                (f.x, f.y, f.metrics) = (c.x, y, c.metrics);
                f.peak = f.peak.max(value);
            }
            None => {
                let f = Finger {
                    source,
                    x: c.x,
                    y,
                    drum: s.layout.at(c.x, y),
                    metrics: c.metrics,
                    began: now,
                    peak: value,
                    fired: false,
                };
                p.fingers.insert((source, c.id), f);
                if s.velocity == Velocity::Fixed {
                    p.fingers.get_mut(&(source, c.id)).unwrap().fired = true;
                    p.fire(Hit { drum: f.drum, velocity: s.fixed }, None, "touch".into());
                }
            }
        }
    }
    p.tick_locked(now);
    p.wake();
}

/// A pressure event from AppKit: stage 0 not pressed, 1 clicked, 2 force-clicked.
pub fn pressure(stage: i64, pressure: f32) {
    let mut p = pads();
    let was = p.pressure.0;
    p.pressure = (stage, pressure);
    if !p.focused || p.settings.velocity != Velocity::Click {
        return;
    }
    let now = Instant::now();
    if stage >= 1 && was == 0 {
        p.clicks += 1;
        // The fingers that landed just before the click are the chord it plays; else the
        // newest finger down.
        let source = p.settings.source;
        let mut down: Vec<Finger> = p.fingers.values().filter(|f| f.source == source).copied().collect();
        down.sort_by_key(|f| std::cmp::Reverse(f.began));
        let chord: Vec<Drum> = down.iter().filter(|f| now - f.began < Duration::from_millis(150)).map(|f| f.drum).collect();
        let drums = if chord.is_empty() { down.first().map(|f| vec![f.drum]).unwrap_or_default() } else { chord };
        if drums.is_empty() {
            p.notes.push("a click with no finger seen: the chosen source sees no touches".into());
        }
        p.pressing = Some(Pressing { at: now, drums, peak: pressure, deep: false });
    }
    if let Some(press) = &mut p.pressing {
        press.peak = press.peak.max(pressure);
        press.deep |= stage >= 2;
    }
    p.tick_locked(now);
    p.wake();
}

/// A pad clicked with the mouse, where there is no trackpad to read (or `--mouse`).
pub fn tap(drum: Drum) {
    let mut p = pads();
    let velocity = p.settings.fixed;
    p.fire(Hit { drum, velocity }, None, "mouse".into());
}

/// The window's frame: windows that closed without a new frame from the source.
pub fn tick() {
    pads().tick_locked(Instant::now());
}

impl Pads {
    fn tick_locked(&mut self, now: Instant) {
        let window = Duration::from_secs_f32(self.settings.window_ms.max(0.0) / 1000.0);
        if let Velocity::Contact(_) = self.settings.velocity {
            let due: Vec<_> = self.fingers.iter().filter(|(_, f)| !f.fired && now - f.began >= window).map(|(k, _)| *k).collect();
            for key in due {
                let f = *self.fingers.get(&key).unwrap();
                self.fingers.get_mut(&key).unwrap().fired = true;
                self.fire_contact(&f, "contact");
            }
        }
        if self.pressing.as_ref().is_some_and(|press| now - press.at >= window || self.pressure.0 == 0) {
            let press = self.pressing.take().unwrap();
            // A click is already a firm press: the softest click plays at half.
            let velocity = if press.deep { 1.0 } else { 0.5 + 0.5 * press.peak.clamp(0.0, 1.0) };
            for drum in press.drums {
                let how = if press.deep { "force click".to_string() } else { "click".to_string() };
                self.fire(Hit { drum, velocity }, Some(press.peak), how);
            }
        }
    }

    fn fire_contact(&mut self, f: &Finger, how: &str) {
        self.peaks.push(f.peak);
        if self.peaks.len() > 32 {
            self.peaks.remove(0);
        }
        if self.settings.auto && self.peaks.len() >= 2 {
            let lo = self.peaks.iter().copied().fold(f32::MAX, f32::min);
            let hi = self.peaks.iter().copied().fold(f32::MIN, f32::max);
            (self.settings.lo, self.settings.hi) = (lo, hi);
        }
        let (lo, hi) = (self.settings.lo, self.settings.hi);
        let velocity = if hi - lo > 1e-6 {
            let t = ((f.peak - lo) / (hi - lo)).clamp(0.0, 1.0);
            0.15 + 0.85 * t.powf(self.settings.curve)
        } else {
            self.settings.fixed
        };
        let how = format!("{how}, {:.0} ms", (Instant::now() - f.began).as_secs_f32() * 1000.0);
        self.fire(Hit { drum: f.drum, velocity }, Some(f.peak), how);
    }

    fn fire(&mut self, hit: Hit, raw: Option<f32>, how: String) {
        if let Some(audio) = &self.audio {
            let _ = audio.send(hit);
        }
        let m = self.fingers.values().find(|f| f.drum == hit.drum).and_then(|f| f.metrics);
        match m {
            Some(m) => eprintln!(
                "hit {:<8} vel {:.2}  peak {:>7.3}  ({how})  now: size {:.3} pressure {:.3} density {:.3} major {:.2} minor {:.2}",
                hit.drum.name(),
                hit.velocity,
                raw.unwrap_or(0.0),
                m.size,
                m.pressure,
                m.density,
                m.major,
                m.minor
            ),
            None => eprintln!("hit {:<8} vel {:.2}  raw {:?}  ({how})", hit.drum.name(), hit.velocity, raw),
        }
        self.fresh.push(hit);
        self.log.push(Logged { drum: hit.drum, velocity: hit.velocity, raw, how });
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn wake(&self) {
        if let Some(ctx) = &self.repaint {
            ctx.request_repaint();
        }
    }

    /// Fingers of the chosen source down now.
    pub fn touching(&self) -> usize {
        self.fingers.values().filter(|f| f.source == self.settings.source).count()
    }
}
