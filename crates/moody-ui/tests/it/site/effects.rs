//! The docs' two pages of what comes with Moody (`site/docs/effects.html`,
//! `instruments.html`): a picture of each built-in's own window while it plays, a short sound
//! of it (`site/audio/`), both at the same settings, and the names, ranges and defaults in the
//! pages' tables. The words are the pages' own, written by hand.

use super::{shoot, site};
use crate::rig::*;
use eframe::egui::{Key, Modifiers};
use moody_dsp::fx::drums::Kit;
use moody_dsp::fx::{BUILTINS, ParamDesc, Unit, delay, newest};
use moody_engine::render::{self, FileKind, Format, Job, Normalize, Planned, Range, Settings, Source as Of};
use moody_engine::{Audio, Media, Rack, save_wav};
use moody_model::board::{BOARD, Board, Cable, IN, Node, OUT};
use moody_model::*;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

const RATE: u32 = 48_000;
/// The loudness every clip is brought to, so that no effect wins by being louder.
const LUFS: f64 = -20.0;
const KBPS: u32 = 128;

type Params = &'static [(&'static str, f64)];

/// What a built-in is shown and heard on, and set to.
struct Demo {
    name: &'static str,
    /// Built-ins before it in the chain (heard in the clip without it too) and after it.
    before: &'static [(&'static str, Params)],
    after: &'static [(&'static str, Params)],
    params: Params,
    on: On,
    /// Values moved while the clip plays, each with its (seconds, to) points, every one a jump.
    moved: &'static [(&'static str, &'static [(f64, f64)])],
}

/// The dry sounds, each a mono file made here.
#[derive(Clone, Copy, PartialEq)]
enum On {
    Strums,
    Riff,
    Melody,
    Drums,
    /// A snare alone, with room between the hits to hear a reverb in. No kick: its low tail
    /// would keep the gated reverb's gate from hearing the next hit.
    Snare,
    /// The drums and a riff, coming down together on a third bar.
    Band,
}

impl On {
    const ALL: [On; 6] = [On::Strums, On::Riff, On::Melody, On::Drums, On::Snare, On::Band];

    fn name(self) -> &'static str {
        match self {
            On::Strums => "Guitar",
            On::Riff => "Riff",
            On::Melody => "Melody",
            On::Drums => "Drums",
            On::Snare => "Snare",
            On::Band => "Band",
        }
    }

    /// Seconds, at 120 bpm; the melody ends with room for a tail.
    fn samples(self) -> Vec<f32> {
        match self {
            On::Strums => {
                let chords: [&[u8]; 4] =
                    [&[45, 52, 57, 60, 64], &[41, 48, 53, 57, 60, 65], &[48, 52, 55, 60, 64], &[43, 47, 50, 55, 59, 67]];
                let notes = chords.iter().enumerate().flat_map(|(n, chord)| {
                    [0.0, 0.75].into_iter().flat_map(move |hit| {
                        let len = if hit == 0.0 { 0.74 } else { 0.5 };
                        chord.iter().enumerate().map(move |(s, key)| (n as f64 * 1.25 + hit + s as f64 * 0.011, *key, len, 0.17))
                    })
                });
                plucked(5.6, notes)
            }
            On::Riff => {
                let keys = [40u8, 40, 43, 45, 40, 47, 45, 43, 40, 40, 43, 45, 50, 47, 45, 43];
                plucked(4.4, keys.iter().enumerate().map(|(n, key)| (n as f64 * 0.25, *key, 0.24, 0.4)))
            }
            On::Melody => {
                let line = [(0.0, 57u8), (0.5, 64), (1.0, 67), (1.25, 69), (1.75, 64), (2.0, 60), (2.5, 62)];
                plucked(6.0, line.into_iter().map(|(at, key)| (at, key, 0.6, 0.4)))
            }
            On::Drums => {
                let mut notes = beat();
                notes.push((30, 46, 90, 1));
                drums(&notes, 4.4)
            }
            On::Snare => drums(&[(0, 38, 120, 1), (8, 38, 120, 1), (14, 38, 95, 1), (16, 38, 115, 1), (24, 38, 122, 1)], 5.6),
            On::Band => {
                let mut notes = beat();
                notes.extend([(32, 36, 120, 1), (32, 49, 100, 1)]);
                let keys = [40u8, 40, 43, 45, 40, 47, 45, 43, 40, 40, 43, 45, 50, 47, 45, 43];
                let riff = keys.iter().enumerate().map(|(n, key)| (n as f64 * 0.25, *key, 0.24, 0.3));
                let last = [40u8, 47, 52].into_iter().map(|key| (4.0, key, 1.5, 0.25));
                drums(&notes, 5.8).iter().zip(plucked(5.8, riff.chain(last))).map(|(d, g)| d + g).collect()
            }
        }
    }
}

/// Two bars of a plain beat, as `instrument` takes its notes.
fn beat() -> Vec<(i64, u8, u8, i64)> {
    let mut notes = Vec::new();
    for b in [0, 16] {
        notes.extend([(b, 36, 120, 1), (b + 7, 36, 95, 1), (b + 10, 36, 110, 1)]);
        notes.extend([(b + 4, 38, 118, 1), (b + 12, 38, 118, 1)]);
        notes.extend((0..16).step_by(2).map(|k| (b + k, 42, if k % 4 == 0 { 95 } else { 65 }, 1)));
    }
    notes
}

/// Moody's own kit playing `notes`, in mono.
fn drums(notes: &[(i64, u8, u8, i64)], secs: f64) -> Vec<f32> {
    heard(&instrument("drums", &[], None, notes, secs), secs).chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

const DEMOS: &[Demo] = &[
    demo(
        "eq",
        On::Strums,
        &[("type_1", 1.0), ("freq_1", 110.0), ("gain_2", -7.0), ("freq_2", 320.0), ("gain_5", 6.0), ("freq_5", 4200.0)],
    ),
    demo("compressor", On::Drums, &[("threshold", -20.0), ("attack", 5.0), ("release", 90.0)]),
    demo("limiter", On::Drums, &[("input", 12.0), ("ceiling", -6.0)]),
    demo("gate", On::Drums, &[("threshold", -8.0), ("release", 30.0), ("hold", 20.0)]),
    demo("saturator", On::Drums, &[("drive", 18.0)]),
    demo("overdrive", On::Strums, &[]),
    demo("distortion", On::Riff, &[]),
    demo("fuzz", On::Riff, &[]),
    demo("reverb", On::Melody, &[]),
    demo("shimmer", On::Melody, &[]),
    demo("plate", On::Snare, &[("decay", 2.5), ("mix", 50.0)]),
    demo("spring", On::Melody, &[]),
    demo("gated", On::Snare, &[("length", 350.0), ("threshold", -24.0), ("mix", 70.0)]),
    demo("reverse", On::Melody, &[("note", 9.0)]),
    demo("convolution", On::Melody, &[("response", 2.0)]),
    demo("cloud", On::Melody, &[("pitch", 4.0), ("mix", 50.0)]),
    demo("delay", On::Melody, &[("mode", 1.0), ("feedback", 45.0), ("mix", 35.0)]),
    demo("tape", On::Melody, &[("feedback", 60.0), ("age", 55.0)]),
    demo("pitch_delay", On::Melody, &[]),
    demo("reverse_delay", On::Melody, &[]),
    demo("multi_tap", On::Drums, &[]),
    demo("granular_delay", On::Melody, &[("mix", 45.0)]),
    // Each catch begins just after a snare, which is then what repeats: three times at the end of
    // the first bar, slower into the last half bar, then as a roll up to the third bar.
    Demo {
        moved: &[
            ("hold", &[(0.0, 0.0), (1.6, 1.0), (1.99, 0.0), (2.73, 1.0), (3.49, 0.0), (3.55, 1.0), (3.99, 0.0), (5.8, 0.0)]),
            ("note", &[(0.0, 4.0), (2.2, 2.0), (3.51, 6.0), (5.8, 6.0)]),
        ],
        ..demo("stutter", On::Band, &[("fall", 2.0)])
    },
    demo("chorus", On::Strums, &[]),
    demo("flanger", On::Strums, &[]),
    demo("phaser", On::Strums, &[("stages", 2.0)]),
    demo("vibrato", On::Melody, &[("depth", 45.0)]),
    demo("tremolo", On::Strums, &[]),
    Demo { after: &[("cab", &[])], ..demo("amp", On::Strums, &[]) },
    Demo { before: &[("distortion", &[])], ..demo("cab", On::Riff, &[]) },
    demo("wah", On::Riff, &[("mode", 1.0)]),
    demo("octaver", On::Riff, &[]),
    demo("synth", On::Riff, &[]),
    demo("board", On::Strums, &[]),
    demo("utility", On::Strums, &[]),
    demo("tuner", On::Riff, &[]),
    demo("analyser", On::Strums, &[]),
    demo("loudness", On::Drums, &[]),
];

const fn demo(name: &'static str, on: On, params: Params) -> Demo {
    Demo { name, before: &[], after: &[], params, on, moved: &[] }
}

/// Those that only measure, or have nothing of their own to hear.
const SILENT: [&str; 4] = ["utility", "tuner", "analyser", "loudness"];

/// Strings plucked (Karplus and Strong's), each `(start, key, seconds, level)`: a short noise
/// round a line as long as the note's period, tuned between samples by an all-pass.
fn plucked(secs: f64, notes: impl IntoIterator<Item = (f64, u8, f64, f32)>) -> Vec<f32> {
    let rate = RATE as f64;
    let mut out = vec![0.0f32; (secs * rate) as usize];
    let mut seed = 0x2468_ace1u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 - 0.5
    };
    for (at, key, len, level) in notes {
        let period = rate / (440.0 * ((key as f64 - 69.0) / 12.0).exp2()) - 0.5;
        let whole = (period - 0.3).floor();
        let part = period - whole;
        let c = ((1.0 - part) / (1.0 + part)) as f32;
        let mut line: Vec<f32> = (0..whole as usize).map(|_| noise()).collect();
        // Softened, as by a finger, and picked off the middle.
        for _ in 0..2 {
            let n = line.len();
            line = (0..n).map(|i| 0.5 * (line[i] + line[(i + 1) % n])).collect();
        }
        let n = line.len();
        line = (0..n).map(|i| line[i] - line[(i + n / 5) % n]).collect();
        let (mut last, mut x1, mut y1) = (0.0f32, 0.0f32, 0.0f32);
        let (from, held) = ((at * rate) as usize, (len * rate) as usize);
        for (i, o) in out.iter_mut().skip(from).take(held + 2400).enumerate() {
            let x = line[i % n];
            let mean = 0.5 * 0.9965 * (x + last);
            last = x;
            let y = c * (mean - y1) + x1;
            (x1, y1) = (mean, y);
            line[i % n] = y;
            let off = if i > held { 1.0 - (i - held) as f32 / 2400.0 } else { 1.0 };
            *o += level * off * x;
        }
    }
    out
}

fn slot(name: &str, params: &[(&str, f64)]) -> FxSlot {
    let params = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let board = (name == BOARD).then(|| Box::new(rig_board()));
    FxSlot { board, ..FxSlot::new(FxKind::Builtin { name: name.into(), version: newest(name), params }) }
}

/// A guitarist's board: a drive into an amp and a cab, split to a chorus and a delay, and mixed.
fn rig_board() -> Board {
    let node = |id: u32, kind: &str, params: Params, x: f32, y: f32| {
        let params = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        Node { id, kind: FxKind::Builtin { name: kind.into(), version: newest(kind), params }, on: true, x, y, file: None }
    };
    let nodes = vec![
        node(2, "overdrive", &[("drive", 35.0)], 16.0, 96.0),
        node(3, "amp", &[("gain", 40.0)], 152.0, 96.0),
        node(4, "cab", &[], 288.0, 96.0),
        node(5, "split", &[], 424.0, 96.0),
        node(6, "chorus", &[], 560.0, 24.0),
        node(7, "delay", &[("mix", 35.0)], 560.0, 184.0),
        node(8, "mix", &[("pan_1", -60.0), ("pan_2", 60.0)], 704.0, 96.0),
    ];
    let cables = [
        (IN, 0, 2, 0),
        (2, 0, 3, 0),
        (3, 0, 4, 0),
        (4, 0, 5, 0),
        (5, 0, 6, 0),
        (5, 1, 7, 0),
        (6, 0, 8, 0),
        (7, 0, 8, 1),
        (8, 0, OUT, 0),
    ];
    let board = Board { nodes, cables: cables.map(|(f, o, t, i)| Cable::new(f, o, t, i)).to_vec(), ..Board::default() };
    board.check().unwrap();
    board
}

/// Parameters that step during a song: the fx, and each one's name and (seconds, value) points.
type Moved<'a> = (FxId, &'a [(&'a str, &'a [(f64, f64)])]);

/// A song of one track at 120 bpm playing `samples` through `fx`.
fn song(samples: &[f32], fx: Vec<FxSlot>, moved: Option<Moved>) -> (Project, Media) {
    let (mut project, mut media) = (Project::new(), Media::new());
    project.props.tempo = TempoMap::constant(120.0, 4, 4).unwrap();
    let source = SourceId::new();
    let frames = samples.len() as u64;
    Op::AddSource(Source { id: source, path: String::new(), hash: String::new(), rate: RATE, channels: 1, frames })
        .apply(&mut project)
        .unwrap();
    media.insert(source, Audio::new(RATE, vec![samples.to_vec()]));
    let mut track = Track::new("Track");
    for (fx, param, points) in moved.iter().flat_map(|(fx, all)| all.iter().map(|(param, points)| (*fx, *param, *points))) {
        let target = AutoTarget::Param { fx, param: param.into() };
        let top = points.iter().fold(1.0f64, |top, p| top.max(p.1));
        let mut lane = AutoLane::new(target, param, Law::Linear, 0.0, top);
        for pair in points.windows(2) {
            lane.points.extend([AutoPoint::new(pair[0].0, pair[0].1), AutoPoint::new(pair[1].0, pair[0].1)]);
        }
        track.automation.lanes.push(lane);
    }
    track.props.fx = fx;
    let lane = track.lanes[0].id;
    Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track }.apply(&mut project).unwrap();
    let item = Item::new(source, 0.0, samples.len() as f64 / RATE as f64, 0.0);
    Op::InsertItem { lane, item }.apply(&mut project).unwrap();
    (project, media)
}

/// A song of an instrument track of `kind`, as Add instrument track makes it, playing `notes`:
/// (start in sixteenths, key, velocity, length in sixteenths), at 120 bpm.
fn instrument(kind: &str, params: Params, file: Option<PathBuf>, notes: &[(i64, u8, u8, i64)], secs: f64) -> (Project, Media) {
    let mut s = moody_core::Session::new(Project::new());
    s.run("track.add_instrument", json!({ "kind": kind })).unwrap();
    let mut project = s.project().clone();
    project.props.tempo = TempoMap::constant(120.0, 4, 4).unwrap();
    let slot = &mut project.tracks[0].props.fx[0];
    slot.file = file.map(|f| f.to_string_lossy().into_owned());
    if let FxKind::Builtin { params: values, .. } = &mut slot.kind {
        values.extend(params.iter().map(|(k, v)| (k.to_string(), *v)));
    }
    if !notes.is_empty() {
        let six = PPQ / 4;
        let notes = notes.iter().map(|&(at, key, vel, len)| Note::new(at * six, len * six - 10, key, vel)).collect();
        let lane = project.tracks[0].lanes[0].id;
        Op::InsertItem { lane, item: Item::new_midi(Clip::new(notes, vec![]), 0.0, secs) }.apply(&mut project).unwrap();
    }
    (project, Media::new())
}

fn heard((project, media): &(Project, Media), secs: f64) -> Vec<f32> {
    let mut kernels = moody_engine::KernelCache::default();
    let rack = &mut Rack::new(moody_engine::builtins());
    let plan = moody_engine::compile_in(project, media, RATE as f64, moody_engine::Quality::Offline, &mut kernels, rack);
    moody_engine::render(Arc::new(plan), 0.0, secs)
}

/// Renders the song to `site/audio/<name>.mp3` as Moody's own Render does.
fn write((project, media): (Project, Media), name: &str, secs: f64) {
    let dir = site().join("audio");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.mp3"));
    let _ = std::fs::remove_file(&path);
    let file = Planned {
        source: Of::Master,
        range: Range::Song,
        from: 0.0,
        to: secs,
        route: vec![],
        count_in: 0,
        name: name.into(),
        base: name.into(),
        path: path.clone(),
        kind: FileKind::Audio,
        note: None,
    };
    let settings = Settings {
        format: Format::Mp3,
        bitrate: KBPS,
        tail: Some(0.0),
        normalize: Normalize::Loudness(LUFS),
        ..Settings::default()
    };
    let job = Job { project, media, settings, rate: RATE, files: vec![file] };
    let plan = Arc::new(job.compile(&mut Rack::new(moody_engine::builtins())));
    render::run(&job, &plan, &render::Progress::default(), &[], |_, r| {
        assert_eq!(r.outcome, render::Outcome::Wrote, "{name}");
        eprintln!("site: {} {:?}", path.display(), r.reading);
    });
}

/// What each effect's live window on the page (`site/docs/try.js`) shows and plays: the clip's
/// sound and track, the values its picture is at, by id, so that it matches the picture and
/// the caption, and the values the clip moves as it plays, with their (seconds, to) points.
#[test]
#[ignore = "writes the site's settings: run by tools/site.sh"]
fn live_window_settings() {
    let mut all = serde_json::Map::new();
    for d in DEMOS {
        let builtin = moody_dsp::fx::builtin(d.name).unwrap();
        // As moody-web's `effects`: an instrument wants notes, the pedal board its graph.
        if builtin.sort() == "Instrument" || d.name == "board" {
            continue;
        }
        let id = |name: &str| builtin.param(name).unwrap().id;
        let mut set: Vec<_> = d.params.iter().map(|(name, value)| json!([id(name), value])).collect();
        // What moves stands where `effect_pictures` shows it.
        set.extend(
            d.moved.iter().map(|(name, points)| json!([id(name), points.iter().map(|p| p.1).find(|v| *v != 0.0).unwrap_or(0.0)])),
        );
        // The cab's clip is the riff through the distortion before it; an amp's cab after it is
        // not in the live window, which has the one effect.
        let sound = match d.before {
            [] => d.on.name().to_lowercase(),
            [("distortion", [])] if d.on == On::Riff => "riff-distorted".into(),
            _ => panic!("{}: a chain before it the live window cannot play", d.name),
        };
        let moves: Vec<_> = d.moved.iter().map(|(name, points)| json!([id(name), points])).collect();
        all.insert(d.name.into(), json!({ "sound": sound, "track": d.on.name(), "set": set, "moves": moves }));
    }
    let text = serde_json::to_string(&all).unwrap() + "\n";
    std::fs::write(site().join("docs/try.json"), text).unwrap();
}

#[test]
#[ignore = "writes the site's sounds: run by tools/site.sh"]
fn effect_sounds() {
    for on in On::ALL {
        let samples = on.samples();
        let secs = samples.len() as f64 / RATE as f64;
        write(song(&samples, vec![], None), &on.name().to_lowercase(), secs);
        for d in DEMOS.iter().filter(|d| d.on == on && !SILENT.contains(&d.name)) {
            let chain = |of: &[(&str, Params)]| of.iter().map(|(n, p)| slot(n, p)).collect::<Vec<_>>();
            let own = slot(d.name, d.params);
            let moved = (!d.moved.is_empty()).then_some((own.id, d.moved));
            write(song(&samples, [chain(d.before), vec![own], chain(d.after)].concat(), moved), d.name, secs);
        }
        if on == On::Riff {
            write(song(&samples, vec![slot("distortion", &[])], None), "riff-distorted", secs);
        }
    }
}

/// The sound the Sampler is given: one plucked A3.
fn pluck() -> PathBuf {
    let path = scratch("site-pluck").join("Pluck.wav");
    let samples = plucked(2.0, [(0.0, 57, 1.9, 0.6)]);
    save_wav(&path, RATE, &samples.iter().flat_map(|x| [*x, *x]).collect::<Vec<_>>()).unwrap();
    path
}

const SAMPLER: Params = &[("root", 57.0), ("release", 400.0)];

/// A line and a chord over the keys.
const PHRASE: [(i64, u8, u8, i64); 13] = [
    (0, 45, 80, 8),
    (0, 57, 84, 2),
    (2, 60, 70, 2),
    (4, 64, 78, 2),
    (6, 69, 92, 4),
    (10, 67, 74, 2),
    (12, 64, 80, 4),
    (8, 41, 74, 8),
    (16, 48, 78, 12),
    (16, 55, 70, 12),
    (17, 60, 72, 11),
    (18, 64, 76, 10),
    (19, 71, 88, 9),
];

/// A handpan's groove, two bars and a last note, with knocks on the shell between.
const KURD: [(i64, u8, u8, i64); 25] = [
    (0, 50, 104, 1),
    (2, 57, 86, 1),
    (3, 38, 45, 1),
    (4, 62, 92, 1),
    (6, 65, 88, 1),
    (7, 38, 42, 1),
    (9, 64, 84, 1),
    (11, 62, 82, 1),
    (12, 57, 90, 1),
    (13, 38, 45, 1),
    (14, 60, 86, 1),
    (16, 50, 106, 1),
    (18, 58, 88, 1),
    (19, 38, 44, 1),
    (20, 62, 92, 1),
    (21, 65, 84, 1),
    (23, 67, 88, 1),
    (24, 69, 98, 1),
    (26, 67, 84, 1),
    (27, 65, 82, 1),
    (28, 62, 92, 1),
    (29, 38, 45, 1),
    (30, 57, 86, 1),
    (32, 50, 102, 1),
    (32, 62, 90, 1),
];

#[test]
#[ignore = "writes the site's sounds: run by tools/site.sh"]
fn instrument_sounds() {
    write(instrument("piano", &[], None, &PHRASE, 6.0), "piano", 6.0);
    write(instrument("handpan", &[("ring", 180.0)], None, &KURD, 9.0), "handpan", 9.0);
    write(instrument("sampler", SAMPLER, Some(pluck()), &PHRASE, 5.0), "sampler", 5.0);
    for kit in Kit::ALL {
        let has = |key: u8| kit.pads().iter().any(|p| p.0 == key);
        let mut notes = Vec::new();
        for bar in 0..2i64 {
            let b = bar * 16;
            notes.extend([(b, 36, 120, 1), (b + 6, 36, 100, 1), (b + 10, 36, 110, 1), (b + 4, 38, 115, 1), (b + 12, 38, 115, 1)]);
            notes.extend((0..14).step_by(2).map(|k| (b + k, 42, if k % 4 == 0 { 100 } else { 70 }, 1)));
            notes.push((b + 14, 46, 90, 1));
            notes.extend([(b + 12, 39, 90, 1), (b + 3, 37, 80, 1), (b + 9, 56, 60, 1)]);
        }
        notes.extend([(29, 50, 105, 1), (30, 47, 105, 1), (31, 45, 115, 1), (32, 49, 110, 1), (32, 36, 120, 1)]);
        notes.extend([(7, 63, 80, 1), (8, 64, 90, 1), (23, 63, 80, 1), (24, 64, 90, 1)]);
        notes.retain(|n| has(n.1));
        let kind = if kit == Kit::Moody { "drums".into() } else { format!("drums:{}", kit.name()) };
        write(instrument(&kind, &[], None, &notes, 5.5), &format!("kit-{}", kit.name()), 5.5);
    }
    let bass: Vec<_> =
        [36u8, 36, 48, 36, 39, 36, 46, 43].iter().cycle().take(16).enumerate().map(|(n, k)| (n as i64 * 2, *k, 100, 2)).collect();
    write(instrument("modular", &[], None, &bass, 5.0), "modular", 5.0);
    let mut sequencer = instrument("modular_sequencer", &[], None, &[], 0.0);
    sequencer.0.props.keys = vec![KeyChange { bar: 0, key: moody_model::Key::new(9, Scale::Minor) }];
    write(sequencer, "modular-sequencer", 8.0);
}

/// The window of `fx`, as it is shown over the song, to `site/img/fx/<name>.png`.
fn shoot_window(rig: &mut Rig, fx: FxId, name: &str) {
    let rect = rig.app.fx_window(fx).unwrap_or_else(|| panic!("{name} has a window")).rect;
    assert!(rect.bottom() < rig.window_size().y, "{name}'s window is whole in sight: {rect:?}");
    shoot(rig, &format!("fx/{name}"), rect, 2.0);
}

/// Opens the window of `fx` and gives it a frame to be laid out in.
fn open_window(rig: &mut Rig, fx: FxId) {
    rig.app.run_menu_with("fx.open_window", json!({ "fx": fx.to_string() }));
    rig.frame(vec![], Modifiers::NONE);
}

#[test]
#[ignore = "writes the site's pictures: run by tools/site.sh"]
fn effect_pictures() {
    std::fs::create_dir_all(site().join("img/fx")).unwrap();
    let dir = scratch("site-effects");
    let files = On::ALL.map(|on| {
        let path = dir.join(format!("{}.wav", on.name()));
        let samples = on.samples();
        save_wav(&path, RATE, &samples.iter().flat_map(|x| [*x, *x]).collect::<Vec<_>>()).unwrap();
        path
    });
    for d in DEMOS {
        // A window of its own for each, so that nothing of one is left in the next.
        let on = On::ALL.iter().position(|on| *on == d.on).unwrap();
        let mut rig = Rig::simulated(&format!("site-fx-{}", d.name), vec![files[on].clone()]);
        rig.on_track(0, "fx.add", json!({ "kind": d.name }));
        let fx = rig.tracks()[0].props.fx[0].id;
        let mut values: Vec<String> = d.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
        // What moves is shown as it is first set to something.
        values.extend(
            d.moved
                .iter()
                .map(|(param, points)| format!("{param}={}", points.iter().map(|p| p.1).find(|v| *v != 0.0).unwrap_or(0.0))),
        );
        if d.name == BOARD {
            lay_out(&mut rig, fx);
        }
        if !values.is_empty() {
            rig.app.session_mut().run("fx.set_params", json!({ "fx": fx.to_string(), "values": values.join(" ") })).unwrap();
        }
        open_window(&mut rig, fx);
        rig.key(Key::Space, Modifiers::NONE);
        for _ in 0..5 {
            rig.wait(0.33);
        }
        if d.name == BOARD {
            select_node(&mut rig, fx, 3);
        }
        shoot_window(&mut rig, fx, d.name);
    }
}

/// Clicks a node of the board `fx`, whose picture and rows are then under the graph.
fn select_node(rig: &mut Rig, fx: FxId, node: u32) {
    let board = rig.app.fx_window(fx).unwrap().params.board.unwrap();
    let at = board.nodes.iter().find(|n| n.id == node).unwrap().rect.center();
    rig.click(at, Modifiers::NONE);
    rig.wait(0.3);
}

/// `rig_board` made on the board `fx` by the actions the window runs.
fn lay_out(rig: &mut Rig, fx: FxId) {
    let board = rig_board();
    let mut run = |id: &str, args: serde_json::Value| {
        rig.app.session_mut().run(id, args.clone()).unwrap_or_else(|e| panic!("{id} {args}: {e}"));
    };
    let fx = fx.to_string();
    let mut values = Vec::new();
    for n in &board.nodes {
        run("board.add_node", json!({ "fx": fx, "kind": n.kind.name(), "x": n.x, "y": n.y, "into": "" }));
        let FxKind::Builtin { params, .. } = &n.kind else { continue };
        values.extend(params.iter().map(|(k, v)| format!("n{}.{k}={v}", n.id)));
    }
    let end = |node: u32, port: u8| match node {
        IN => "in".to_string(),
        OUT => "out".to_string(),
        n => format!("{n}.{port}"),
    };
    run("board.disconnect", json!({ "fx": fx, "to": "out" }));
    for c in &board.cables {
        run("board.connect", json!({ "fx": fx, "from": end(c.from, c.out), "to": end(c.to, c.input) }));
    }
    run("fx.set_params", json!({ "fx": fx, "values": values.join(" ") }));
}

#[test]
#[ignore = "writes the site's pictures: run by tools/site.sh"]
fn instrument_pictures() {
    std::fs::create_dir_all(site().join("img/fx")).unwrap();
    for (kind, name) in [
        ("piano", "piano"),
        ("handpan", "handpan"),
        ("drums", "drums"),
        ("sampler", "sampler"),
        ("modular", "modular"),
        ("modular_sequencer", "modular-sequencer"),
    ] {
        let mut rig = Rig::simulated(&format!("site-{name}"), vec![]);
        rig.app.session_mut().run("track.add_instrument", json!({ "kind": kind })).unwrap();
        rig.frame(vec![], Modifiers::NONE);
        let row = rig.tracks().iter().position(|t| !t.props.fx.is_empty()).unwrap();
        let fx = rig.tracks()[row].props.fx[0].id;
        if kind == "sampler" {
            rig.app.session_mut().run("fx.set_file", json!({ "fx": fx.to_string(), "path": pluck().to_string_lossy() })).unwrap();
            let values = SAMPLER.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ");
            rig.app.session_mut().run("fx.set_params", json!({ "fx": fx.to_string(), "values": values })).unwrap();
        }
        open_window(&mut rig, fx);
        rig.wait(0.5);
        if kind == "piano" {
            // A chord let ring under the pedal: one pointer, so key after key.
            let params = rig.app.fx_window(fx).unwrap().params;
            let sustain = params.pedals.iter().find(|(cc, _)| *cc == 64).unwrap().1;
            rig.click(sustain.center(), Modifiers::NONE);
            let view = params.view.unwrap();
            for white in [16, 20, 23, 25, 27] {
                rig.click(crate::instruments::piano_white(view, white, 0.9), Modifiers::NONE);
            }
            rig.app.hear_device(0.1);
            rig.frame(vec![], Modifiers::NONE);
        }
        if kind.starts_with("modular") {
            let board = rig.tracks()[row].props.fx[0].board().into_owned();
            select_node(&mut rig, fx, board.nodes.iter().find(|n| n.kind.name() == "filter").unwrap().id);
        }
        shoot_window(&mut rig, fx, name);
    }
}

/// A value as the pages write it.
fn shown(p: &ParamDesc, v: f64) -> String {
    let number = |v: f64| {
        let text = if v.fract().abs() < 1e-9 { format!("{v:.0}") } else { format!("{v}") };
        text.replace('-', "−")
    };
    let hertz = |v: f64| if v >= 1000.0 { format!("{} kHz", number(v / 1000.0)) } else { format!("{} Hz", number(v)) };
    match p.unit {
        Unit::Db => format!("{} dB", number(v)),
        Unit::Percent => format!("{} %", number(v)),
        Unit::Toggle => if v >= 0.5 { "on" } else { "off" }.into(),
        Unit::Hz => hertz(v),
        Unit::Ms if v >= 1000.0 => format!("{} s", number(v / 1000.0)),
        Unit::Ms => format!("{} ms", number(v)),
        Unit::Seconds => format!("{} s", number(v)),
        Unit::Ratio => format!("{}:1", number(v)),
        Unit::Q => number(v),
        Unit::DbPerOctave => format!("{} dB/oct", number(v)),
        Unit::Semitones => format!("{} st", number(v)),
        Unit::Choice(names) => names[v as usize].into(),
        Unit::Note => {
            let names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
            format!("{}{}", names[v as usize % 12], number((v / 12.0).floor() - 1.0))
        }
    }
}

fn range(builtin: &str, p: &ParamDesc) -> String {
    match p.unit {
        Unit::Toggle => "on, off".into(),
        // A note value: too many to list.
        Unit::Choice(names) if names.len() > 8 && names.contains(&delay::NOTES[12]) => {
            format!("{}, {} to {}", names[0], names[1], names[12])
        }
        Unit::Choice(names) => names.join(", "),
        _ => {
            let end = |v: f64| match p.is_off(builtin, v) {
                true => format!("{} (off)", shown(p, v)),
                false => shown(p, v),
            };
            let (from, to) = (end(p.min), end(p.max));
            // The unit once, where both ends have the same.
            match (from.split_once(' '), to.split_once(' ')) {
                (Some((a, u)), Some((_, w))) if u == w => format!("{a} to {to}"),
                _ => format!("{from} to {to}"),
            }
        }
    }
}

/// The rows a page has for a built-in: every value but those set in its picture, and of the
/// EQ's bands and the drums' pads the first only, as they are alike.
fn rows() -> Vec<(String, &'static ParamDesc)> {
    let alike = |p: &ParamDesc| {
        let nth = |head: &str| p.group.strip_prefix(head).is_some_and(|n| n != "1");
        nth("Band ") || nth("Pad ")
    };
    let of = |b: &'static moody_dsp::fx::Builtin| b.params.iter().map(move |p| (format!("{}/{}", b.name, p.name), p));
    BUILTINS.iter().flat_map(of).filter(|(_, p)| !p.in_picture && !alike(p)).collect()
}

/// Fills the name, the range and the default of each row (`<tr data-set="reverb/size">`) of
/// the two pages from the built-ins themselves, and says what a page lacks or has too much.
#[test]
#[ignore = "writes the site's tables: run by tools/site.sh"]
fn effect_tables() {
    let mut wanted = rows();
    let mut unknown = Vec::new();
    for page in ["effects", "instruments"] {
        let path = site().join(format!("docs/{page}.html"));
        let text = std::fs::read_to_string(&path).unwrap();
        let mut out = String::new();
        for line in text.lines() {
            let key = line.strip_prefix("<tr data-set=\"").and_then(|l| l.split_once('"')).map(|(key, _)| key);
            match key.map(|key| (key, wanted.iter().position(|(k, _)| k == key))) {
                None => out.push_str(line),
                Some((key, None)) => {
                    unknown.push(key.to_string());
                    out.push_str(line);
                }
                Some((key, Some(n))) => {
                    let p = wanted.remove(n).1;
                    let builtin = key.split('/').next().unwrap();
                    let starts = match p.is_off(builtin, p.default) {
                        true => "off".into(),
                        false => shown(p, p.default),
                    };
                    let does = line.split("<td>").nth(2).and_then(|c| c.split("</td>").next()).unwrap_or("");
                    assert!(!does.is_empty(), "{key} does not say what it does");
                    out.push_str(&format!(
                        "<tr data-set=\"{key}\"><td>{}</td><td>{does}</td><td>{}</td><td>{}</td></tr>",
                        super::esc(p.title),
                        super::esc(&range(builtin, p)),
                        super::esc(&starts),
                    ));
                }
            }
            out.push('\n');
        }
        std::fs::write(&path, out).unwrap();
        eprintln!("site: {}", path.display());
    }
    let missing: Vec<&String> = wanted.iter().map(|(k, _)| k).collect();
    assert!(missing.is_empty() && unknown.is_empty(), "not on the pages: {missing:?}; on them and not in Moody: {unknown:?}");
}
