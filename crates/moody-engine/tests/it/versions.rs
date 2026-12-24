//! Holds every version of every built-in, and of the stretching, to how it sounded when it was
//! released (design page `#soundversions`): a song keeps its versions, so an old one that
//! changes changes songs. Each is played at a fixed input, at its defaults and at a few
//! settings, and what comes out is measured: how loud each band of each stretch of time is,
//! left and right. `versions.txt` has the measures of every version there is, version 1's
//! from the code of 0.1.0-alpha.3. They allow for another CPU's rounding, not for a change
//! that could be heard.
//!
//! When this fails, a change altered a version that is out: make it a new version instead
//! (`moody-dsp/src/fx/versions.rs` says how). A new built-in or version has no lines yet:
//! `MOODY_NEW_VERSIONS=1 cargo test -p moody-engine --test it versions::` adds the missing
//! ones, and never changes one that is there. Until the release a new version is still made
//! in; its lines are then deleted and written again.

use crate::tune::Song;
use moody_core::drums::{DRUMS, SAMPLER, drum_machine_with};
use moody_dsp::complex::Complex;
use moody_dsp::fx::{BUILTINS, Builtin, Fx, ParamDesc, Unit, board, builtin_or_node_at, drums::Kit, modular, versions};
use moody_dsp::midi::MidiEvent;
use moody_dsp::spectrum::Fft;
use moody_engine::{board_param_id, make_builtin_slot};
use moody_model::board::{BOARD, Board, Cable, IN, MidiCable, Node, OUT, Wire};
use moody_model::{FxKind, FxSlot, Op, StretchMode, Warp, WarpMarker, stretching};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::sync::Mutex;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;
const SECS: f64 = 3.0;

/// The bands' edges, Hz, and how many stretches of time a sound is cut into.
const EDGES: [f64; 9] = [20.0, 120.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 20_000.0];
const SLICES: usize = 6;
/// Quieter than this is as good as silent; two levels this far apart are not the same, dB.
const FLOOR_DB: f64 = -70.0;
const NEAR_DB: f64 = 0.5;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/versions.txt");

/// What is measured, by its name in the file, and how it is played.
type Case = (String, Box<dyn Fn() -> Heard + Send + Sync>);

struct Heard {
    /// What it adds, in frames: a sound that comes later is not the same sound in a mix.
    latency: usize,
    l: Vec<f32>,
    r: Vec<f32>,
}

/// A number from 0 to 1 that only `name` and `n` decide.
fn chance(name: &str, n: usize) -> f64 {
    let hash = name.bytes().chain([n as u8]).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    ((hash ^ (hash >> 29)) % 1000) as f64 / 999.0
}

/// The value of `d` in setting `n`: its default in the first, then each choice in turn, and
/// for a number somewhere away from its ends.
fn value(d: &ParamDesc, n: usize) -> f64 {
    match d.unit {
        _ if n == 0 => d.default,
        Unit::Choice(_) | Unit::Toggle => {
            let count = d.max - d.min + 1.0;
            d.min + (d.default - d.min + n as f64) % count
        }
        _ => d.value_at(0.2 + 0.6 * chance(d.name, n)),
    }
}

/// How many settings show what `params` can do: enough for each of its choices to be heard.
fn settings(params: &[ParamDesc]) -> usize {
    let choices = params.iter().filter(|d| matches!(d.unit, Unit::Choice(_))).map(|d| (d.max - d.min) as usize + 1);
    choices.max().unwrap_or(0).clamp(3, 8)
}

fn values(params: &[ParamDesc], n: usize) -> BTreeMap<String, f64> {
    params.iter().map(|d| (d.name.to_string(), value(d, n))).collect()
}

/// Values a built-in got after its version 1 was out. The songs made before have none, so they
/// stay at their defaults here: what is held is that they then change nothing.
const ADDED: [(&str, &str); 2] = [("distortion", "clean"), ("fuzz", "clean")];

/// Setting `n` of `known`, as `values` where they get along: a sampler that ends before it
/// starts says nothing.
fn setting(known: &Builtin, n: usize) -> BTreeMap<String, f64> {
    let mut set = values(known.params, n);
    set.retain(|name, _| !ADDED.contains(&(known.name, name.as_str())));
    if known.name == SAMPLER && n > 0 {
        let spread = [("start", 2.0), ("end", 95.0), ("loop_start", 30.0), ("loop_end", 60.0)];
        set.extend(spread.map(|(name, at)| (name.to_string(), at + (n % 4) as f64)));
        // Heard within the notes' 170 ms.
        set.insert("attack".into(), 3.0 * n as f64);
    }
    set
}

/// The numbers of the versions of `name`.
fn numbers(name: &str) -> Vec<u32> {
    match versions(name) {
        [] => vec![1],
        all => all.iter().map(|v| v.number).collect(),
    }
}

/// What every effect hears: plucked strings a little apart left and right, that die away far
/// enough for a gate to close, over a faint hiss, two bursts of noise, and silence at the
/// end for what rings on.
fn input() -> (Vec<f32>, Vec<f32>) {
    let mut seed = 0x1234_5678u32;
    let side = |shift: f64, seed: &mut u32| -> Vec<f32> {
        (0..(SECS * RATE) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                if t >= 2.0 {
                    return 0.0;
                }
                let since = (t - shift).max(0.0) % 0.5;
                let hz = [110.0, 164.81, 220.0, 329.63][((t - shift).max(0.0) / 0.5) as usize];
                let string: f64 = (1..30).map(|h| (TAU * hz * h as f64 * since).sin() / h as f64).sum();
                *seed ^= *seed << 13;
                *seed ^= *seed >> 17;
                *seed ^= *seed << 5;
                let noise = *seed as f64 / u32::MAX as f64 - 0.5;
                let burst = if (0.75..0.8).contains(&t) || (1.6..1.7).contains(&t) { 0.4 * noise } else { 0.003 * noise };
                (0.25 * string * (-since * 11.0).exp() + burst) as f32
            })
            .collect()
    };
    (side(0.0, &mut seed), side(0.004, &mut seed))
}

/// What every instrument plays: single notes from low to high, soft and hard, then a chord
/// under the sustain pedal.
fn notes() -> Vec<MidiEvent> {
    let at = |t: f64| (t * RATE) as u32;
    let single = [(28, 90), (40, 60), (52, 110), (64, 40), (76, 100), (96, 80)];
    let mut events = Vec::new();
    for (n, (key, vel)) in single.into_iter().enumerate() {
        let t = 0.2 * n as f64;
        events.extend([MidiEvent::note_on(at(t), 0, key, vel), MidiEvent::note_off(at(t + 0.17), 0, key, 64)]);
    }
    events.push(MidiEvent { frame: at(1.3), bytes: [0xb0, 64, 127] });
    for key in [45, 57, 61, 64] {
        events.extend([MidiEvent::note_on(at(1.3), 0, key, 85), MidiEvent::note_off(at(1.7), 0, key, 64)]);
    }
    events.push(MidiEvent { frame: at(2.3), bytes: [0xb0, 64, 0] });
    events.sort_by_key(|e| e.frame);
    events
}

/// When the switches of a setting are turned, seconds: a freeze or a stutter turned on before
/// anything was heard holds silence.
const SWITCHED: f64 = 1.1;

/// What `fx` makes of `l`, `r` and `events`, its values `later` set at `SWITCHED`.
fn play(fx: &mut dyn Fx, (mut l, mut r): (Vec<f32>, Vec<f32>), events: &[MidiEvent], later: &[(u32, f64)]) -> Heard {
    let latency = fx.latency();
    let switched = (SWITCHED * RATE) as usize / BLOCK;
    for (n, (l, r)) in l.chunks_mut(BLOCK).zip(r.chunks_mut(BLOCK)).enumerate() {
        let from = (n * BLOCK) as u32;
        let now: Vec<MidiEvent> = events
            .iter()
            .filter(|e| (from..from + l.len() as u32).contains(&e.frame))
            .map(|e| MidiEvent { frame: e.frame - from, bytes: e.bytes })
            .collect();
        if n == switched {
            later.iter().for_each(|(id, value)| fx.set_param(*id, *value));
        }
        fx.notes(&now, 0);
        fx.process(l, r);
    }
    Heard { latency, l, r }
}

/// `known`, made and set as the rack does, given what it needs to be heard.
fn play_builtin(known: &Builtin, slot: FxSlot) -> Heard {
    let mut fx = make_builtin_slot(&slot).expect("a version Moody has");
    // A response of its own for a convolution, a note for a sampler.
    if matches!(known.name, "convolution" | SAMPLER) {
        let ring = |i: usize| (TAU * 261.63 * i as f64 / RATE).sin() * (-(i as f64) / 9_000.0).exp();
        fx.take_file(vec![(0..24_000).map(|i| 0.5 * ring(i) as f32).collect()], RATE);
    }
    fx.prepare(RATE, BLOCK);
    let mut later = Vec::new();
    if let FxKind::Builtin { params, .. } = &slot.kind {
        for (name, value) in params {
            let desc = known.param(name).expect("one of its own");
            if desc.unit == Unit::Toggle && *value != desc.default {
                later.push((desc.id, *value));
                fx.set_param(desc.id, desc.default);
            } else {
                fx.set_param(desc.id, *value);
            }
        }
    }
    fx.reset();
    let silence = || (vec![0.0; (SECS * RATE) as usize], vec![0.0; (SECS * RATE) as usize]);
    match known.name {
        // Every pad in turn.
        DRUMS => {
            let strike =
                |(n, pad): (usize, &moody_model::Pad)| MidiEvent::note_on((n as f64 * 0.17 * RATE) as u32, 0, pad.key, 100);
            let hits: Vec<MidiEvent> = slot.pads.iter().enumerate().map(strike).collect();
            play(fx.as_mut(), silence(), &hits, &later)
        }
        _ if fx.takes_notes() => play(fx.as_mut(), silence(), &notes(), &later),
        _ => play(fx.as_mut(), input(), &[], &later),
    }
}

/// A board that holds every node only a board has: a voice of a Modular with noise in it, shaped
/// by an LFO, a random voltage and what comes in, split and mixed back; and a sequencer
/// that plays beside it.
fn patch(version: &dyn Fn(&str) -> u32, n: usize) -> Board {
    let node = |id: u32, name: &str, set: &[(&str, f64)]| {
        let known = builtin_or_node_at(name, version(name)).expect("a version Moody has");
        let mut params = values(known.params, n);
        params.extend(set.iter().map(|(k, v)| (k.to_string(), *v)));
        Node {
            id,
            kind: FxKind::Builtin { name: name.into(), version: version(name), params },
            on: true,
            x: 0.0,
            y: 0.0,
            file: None,
        }
    };
    let wire = |from: u32, out: u8, to: u32, value: &str, amount: f64| Wire { from, out, to, value: value.into(), amount };
    Board {
        nodes: vec![
            node(2, "midi_in", &[("channel", 0.0)]),
            node(3, "midi_cv", &[("voices", 4.0)]),
            node(4, "osc", &[("level", -6.0)]),
            node(5, "noise", &[("level", -18.0)]),
            node(6, "mix", &[]),
            node(7, "filter", &[]),
            node(8, "vca", &[("output", -9.0)]),
            node(9, "env", &[]),
            node(10, "voices", &[]),
            node(11, "lfo", &[]),
            node(12, "random", &[]),
            node(13, "slew", &[]),
            node(14, "follower", &[]),
            node(15, "split", &[]),
            node(16, "mix", &[]),
            node(17, "sequencer", &[]),
            node(18, "quantize", &[]),
            node(19, "osc", &[("level", -12.0)]),
            node(20, "vca", &[("output", -12.0)]),
            node(21, "cv_midi", &[]),
            node(22, "midi_out", &[]),
        ],
        cables: vec![
            Cable::new(4, 0, 6, 0),
            Cable::new(5, 0, 6, 1),
            Cable::new(6, 0, 7, 0),
            Cable::new(7, 0, 8, 0),
            Cable::new(8, 0, 10, 0),
            Cable::new(10, 0, 15, 0),
            Cable::new(15, 0, 16, 0),
            Cable::new(15, 1, 16, 1),
            Cable::new(16, 0, OUT, 0),
            Cable::new(IN, 0, 14, 0),
            Cable::new(19, 0, 20, 0),
            Cable::new(20, 0, OUT, 0),
        ],
        wires: vec![
            wire(3, 0, 4, "pitch", 1.0),
            wire(3, 1, 9, "gate", 1.0),
            wire(9, 0, 8, "level", 1.0),
            wire(11, 0, 4, "width", 0.3),
            wire(12, 0, 13, "input", 1.0),
            wire(13, 0, 7, "cutoff", 0.3),
            wire(14, 0, 8, "pan", 0.5),
            wire(17, 0, 18, "input", 1.0),
            wire(18, 0, 19, "pitch", 1.0),
            wire(17, 1, 20, "level", 1.0),
            wire(18, 0, 21, "pitch", 1.0),
            wire(17, 1, 21, "gate", 1.0),
        ],
        midi: vec![MidiCable { from: 2, to: 3 }, MidiCable { from: 21, to: 22 }],
        ..Board::default()
    }
}

/// A board of its own `version`, playing `graph`, its own values those of setting `n`.
fn play_board(version: u32, graph: Board, n: usize) -> Heard {
    graph.check().expect("a patch that can be wired");
    let known = builtin_or_node_at(BOARD, version).expect("a version Moody has");
    let kind = FxKind::Builtin { name: BOARD.into(), version, params: values(known.params, n) };
    let slot = FxSlot { board: Some(Box::new(graph.clone())), ..FxSlot::new(kind) };
    let mut fx = make_builtin_slot(&slot).expect("a board");
    fx.prepare(RATE, BLOCK);
    let own = known.params.iter().map(|d| (d.name.to_string(), value(d, n)));
    let nodes = graph.nodes.iter().flat_map(|node| {
        let FxKind::Builtin { params, .. } = &node.kind else { return Vec::new() };
        params.iter().map(|(k, v)| (Board::value_key(node.id, k), *v)).collect()
    });
    for (key, value) in own.chain(nodes) {
        fx.set_param(board_param_id(&graph, &key).unwrap_or_else(|| panic!("no value {key}")), value);
    }
    for (place, w) in graph.wires.iter().enumerate() {
        fx.set_param(board::node_param(board::WIRES, place as u32), w.amount);
    }
    fx.reset();
    play(fx.as_mut(), input(), &notes(), &[])
}

/// A sung line in an item, `r` times as long, `semitones` up and, `tuned`, its first note moved.
fn play_item(version: u32, mode: StretchMode, r: f64, semitones: f64, tuned: bool) -> Heard {
    let secs = 1.5;
    let sung: Vec<f32> = {
        let mut phase = 0.0;
        (0..(secs * RATE) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                let hz = if t < 0.7 { 196.0 } else { 246.94 };
                phase += hz * 2f64.powf(0.3 * (TAU * 5.5 * t).sin() / 12.0) / RATE;
                let tone: f64 = (1..14).map(|h| (TAU * phase * h as f64).sin() / h as f64).sum();
                // A consonant where the note changes, for a hit to be found at.
                let level = ((t % 0.7) / 0.01).min(1.0) * if (0.62..0.7).contains(&t) { 0.02 } else { 1.0 };
                (0.2 * tone * level) as f32
            })
            .collect()
    };
    let mut song = Song::new(sung);
    if tuned {
        song.run("pitch.shift_notes", 0, json!({ "by": 2.0 }));
    }
    let mut item = song.item();
    if r != 1.0 {
        item.len = secs * r;
        item.warp = Warp(vec![WarpMarker { at: 0.0, src: 0.0 }, WarpMarker { at: secs * r, src: secs }]);
        song.secs = secs * r;
    }
    (item.transpose, item.stretch_mode, item.stretch_version) = (semitones, mode, version);
    song.s
        .edit("Stretch", |t| {
            t.apply(Op::SetItem(item.clone()))?;
            // The first stretch takes the newest: the one asked for is set after it.
            t.apply(Op::SetItem(item))
        })
        .unwrap();
    let heard = song.render();
    let side = |at: usize| heard.iter().skip(at).step_by(2).copied().collect();
    Heard { latency: 0, l: side(0), r: side(1) }
}

/// Everything there is to hold: each built-in at each version and setting, the board's own nodes
/// in a patch, and an item stretched, transposed and tuned each way.
fn cases() -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for b in BUILTINS.iter().filter(|b| b.name != BOARD) {
        for version in numbers(b.name) {
            let known = builtin_or_node_at(b.name, version).expect("a version Moody has");
            let kits: &[Option<Kit>] = match b.name {
                DRUMS => &Kit::ALL.map(Some),
                _ => &[None],
            };
            for &kit in kits {
                for n in 0..settings(known.params) {
                    let of = kit.map_or(String::new(), |k| format!(":{}", k.name()));
                    let play = move || {
                        let mut slot = kit.map_or_else(|| FxSlot::new(FxKind::builtin(known.name)), drum_machine_with);
                        slot.kind = FxKind::Builtin { name: known.name.into(), version, params: setting(known, n) };
                        play_builtin(known, slot)
                    };
                    cases.push((format!("{}{of} v{version} {n}", b.name), Box::new(play)));
                }
            }
        }
    }
    // The patch with every node at its first version, then with each node that has more at
    // each of its others.
    for version in numbers(BOARD) {
        for n in 0..5 {
            cases.push((format!("board v{version} {n}"), Box::new(move || play_board(version, patch(&|_| 1, n), n))));
        }
    }
    for node in board::NODES.iter().chain(modular::NODES) {
        for version in numbers(node.name).into_iter().filter(|v| *v != 1) {
            for n in 0..5 {
                let of = move |name: &str| if name == node.name { version } else { 1 };
                cases.push((format!("board:{} v{version} {n}", node.name), Box::new(move || play_board(1, patch(&of, n), n))));
            }
        }
    }
    for v in stretching::versions() {
        for (mode, name) in StretchMode::ALL.map(|m| (m, m.name())) {
            for (what, r, semitones) in [("slower", 1.4, 0.0), ("faster", 0.8, 0.0), ("up", 1.0, 3.0), ("down", 1.0, -4.0)] {
                let play = move || play_item(v.number, mode, r, semitones, false);
                cases.push((format!("stretch:{name} v{} {what}", v.number), Box::new(play)));
            }
        }
        cases.push((
            format!("stretch:tuned v{} up", v.number),
            Box::new(move || play_item(v.number, StretchMode::General, 1.0, 0.0, true)),
        ));
    }
    cases
}

/// How loud each band is in each stretch of `x`, dB, in the order of the bands, then of time.
fn levels(x: &[f32]) -> Vec<f64> {
    const N: usize = 2048;
    let fft = Fft::new(N);
    let slice = x.len() / SLICES;
    let mut out = Vec::new();
    for s in 0..SLICES {
        let part = &x[s * slice..(s + 1) * slice];
        let mut power = [0.0; EDGES.len() - 1];
        let frames = (part.len() - N) / (N / 2) + 1;
        for f in 0..frames {
            let mut buf = [Complex::default(); N];
            for (i, c) in buf.iter_mut().enumerate() {
                let w = 0.5 - 0.5 * (TAU * i as f64 / N as f64).cos();
                c.re = w * part[f * N / 2 + i] as f64;
            }
            fft.run(&mut buf);
            for (bin, c) in buf[1..N / 2].iter().enumerate() {
                let hz = (bin + 1) as f64 * RATE / N as f64;
                if let Some(band) = EDGES.windows(2).position(|e| (e[0]..e[1]).contains(&hz)) {
                    power[band] += c.norm().powi(2);
                }
            }
        }
        // Where a sine at full scale reads about 0.
        let full = frames as f64 * (N as f64 / 4.0).powi(2) * 1.5;
        out.extend(power.map(|p| (10.0 * (p / full).max(1e-12).log10()).max(FLOOR_DB)));
    }
    out
}

/// A case's line: its name, what it adds in frames, and its levels in tenths of a dB.
fn line(name: &str, heard: &Heard) -> String {
    let all = levels(&heard.l).into_iter().chain(levels(&heard.r));
    let levels: Vec<String> = all.map(|db| format!("{}", (db * 10.0).round() as i64)).collect();
    format!("{name} | {} | {}", heard.latency, levels.join(" "))
}

/// What of `now` is not as `then` has it, in words; none when they sound the same.
fn differs(then: &str, now: &str) -> Option<String> {
    let parts = |line: &str| -> (String, Vec<f64>) {
        let mut fields = line.split(" | ").skip(1);
        let latency = fields.next().unwrap_or_default().to_string();
        let levels = fields.next().unwrap_or_default().split(' ').filter_map(|n| n.parse::<f64>().ok()).map(|n| n / 10.0);
        (latency, levels.collect())
    };
    let ((was, a), (is, b)) = (parts(then), parts(now));
    if was != is {
        return Some(format!("{is} frames late, was {was}"));
    }
    if a.len() != b.len() {
        return Some(format!("{} levels, were {}", b.len(), a.len()));
    }
    let bands = EDGES.len() - 1;
    let (at, off) = a.iter().zip(&b).map(|(a, b)| b - a).enumerate().max_by(|x, y| x.1.abs().total_cmp(&y.1.abs()))?;
    (off.abs() > NEAR_DB).then(|| {
        let side = if at < bands * SLICES { "left" } else { "right" };
        let (slice, band) = ((at % (bands * SLICES)) / bands, at % bands);
        format!("{off:+.1} dB at {:.0}–{:.0} Hz in part {} of {SLICES}, {side}", EDGES[band], EDGES[band + 1], slice + 1)
    })
}

/// Every case, played on all the cores there are.
fn measured() -> Vec<String> {
    let cases = cases();
    let next = Mutex::new(0..cases.len());
    let lines = Mutex::new(vec![String::new(); cases.len()]);
    let work = || {
        loop {
            let Some(n) = next.lock().unwrap().next() else { return };
            let (name, play) = &cases[n];
            let line = line(name, &play());
            lines.lock().unwrap()[n] = line;
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(work);
        }
    });
    lines.into_inner().unwrap()
}

#[test]
fn every_version_sounds_as_it_did_when_it_was_released() {
    let kept = std::fs::read_to_string(FILE).unwrap_or_default();
    let name = |line: &str| line.split(" | ").next().unwrap_or_default().to_string();
    let then: BTreeMap<String, &str> = kept.lines().filter(|l| !l.is_empty()).map(|l| (name(l), l)).collect();
    let now = measured();
    let missing: Vec<&String> = now.iter().filter(|l| !then.contains_key(&name(l))).collect();
    if !missing.is_empty() && std::env::var_os("MOODY_NEW_VERSIONS").is_some() {
        let mut all = kept.clone();
        missing.iter().for_each(|l| all += &format!("{l}\n"));
        std::fs::write(FILE, all).unwrap();
        println!("{} lines added to {FILE}", missing.len());
    } else {
        let names: Vec<String> = missing.iter().map(|l| name(l)).collect();
        assert!(names.is_empty(), "not in versions.txt yet, see the top of versions.rs: {}", names.join(", "));
    }
    let changed: Vec<String> = now
        .iter()
        .filter_map(|l| Some((name(l), differs(then.get(&name(l))?, l)?)))
        .map(|(name, what)| format!("{name}: {what}"))
        .collect();
    assert!(
        changed.is_empty(),
        "a version that is out sounds different, so songs made with it would change. Make the change a new version \
         (moody-dsp/src/fx/versions.rs says how):\n{}",
        changed.join("\n")
    );
    let there: BTreeSet<String> = now.iter().map(|l| name(l)).collect();
    let gone: Vec<&String> = then.keys().filter(|n| !there.contains(*n)).collect();
    assert!(gone.is_empty(), "versions songs may play are gone: {gone:?}");
}

#[test]
fn the_measure_of_a_version_tells_a_change_that_could_be_heard() {
    let known = builtin_or_node_at("reverb", 1).unwrap();
    let heard = |change: &dyn Fn(&mut BTreeMap<String, f64>)| {
        let mut params = values(known.params, 0);
        change(&mut params);
        line("reverb", &play_builtin(known, FxSlot::new(FxKind::Builtin { name: "reverb".into(), version: 1, params })))
    };
    let plain = heard(&|_| {});
    assert_eq!(differs(&plain, &heard(&|_| {})), None, "the same again");
    let longer = heard(&|p| *p.get_mut("decay").unwrap() *= 1.15);
    assert!(differs(&plain, &longer).is_some(), "a tail a seventh longer");
}
