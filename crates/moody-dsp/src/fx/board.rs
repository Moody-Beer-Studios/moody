//! The Pedal board (design page `#guitar`): fx wired as a graph. In and Out have rows of
//! their own (the board's own parameters); each node between them is any fx, or a Split
//! (one way into two: a copy, the lows and the highs, the sides, mid and side) or a Mix (up
//! to four ways into one, each with a level, a pan and a polarity). An output may feed
//! several cables and an input sums all that come in. The nodes run in an order worked out
//! off the audio thread, each into a buffer of its own; where ways of different latency
//! meet, the earlier is held back to meet the later, so a split and mixed signal never
//! combs, and the board reports its longest way as its latency.
//!
//! A node's values are the board's, numbered `node << 12 | value` (`ON` for its light), so
//! that they are set and automated as any built-in's are.

use super::gate::{self, Gate};
use super::svf::{Coefs, FilterKind, Svf};
use super::{Builtin, Fx, Glide, ParamDesc, Readout, Unit};
use crate::db_to_gain;
use std::sync::Arc;

pub const IN_GAIN: u32 = 0;
pub const IN_CHANNELS: u32 = 1;
pub const GATE: u32 = 2;
pub const GATE_THRESHOLD: u32 = 3;
pub const GATE_RELEASE: u32 = 4;
pub const OUT_LEVEL: u32 = 5;
pub const OUT_CHANNELS: u32 = 6;
pub const WIDTH: u32 = 7;
pub const PAN: u32 = 8;

pub const IN_CHANNEL_NAMES: &[&str] = &["Mono", "Stereo", "Left", "Right"];
pub const OUT_CHANNEL_NAMES: &[&str] = &["Stereo", "Mono"];

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::new(IN_GAIN, "in_gain", "Gain", -24.0, 24.0, 0.0, Unit::Db).in_group("In"),
    ParamDesc::new(IN_CHANNELS, "in_channels", "Channels", 0.0, 3.0, 1.0, Unit::Choice(IN_CHANNEL_NAMES)).in_group("In"),
    ParamDesc::new(GATE, "gate", "Gate", 0.0, 1.0, 0.0, Unit::Toggle).in_group("In"),
    ParamDesc::new(GATE_THRESHOLD, "gate_threshold", "Threshold", -80.0, 0.0, -60.0, Unit::Db).in_group("In"),
    ParamDesc::new(GATE_RELEASE, "gate_release", "Release", 5.0, 2000.0, 120.0, Unit::Ms).in_group("In"),
    ParamDesc::new(OUT_LEVEL, "out_level", "Level", -24.0, 12.0, 0.0, Unit::Db).in_group("Out"),
    ParamDesc::new(OUT_CHANNELS, "out_channels", "Channels", 0.0, 1.0, 0.0, Unit::Choice(OUT_CHANNEL_NAMES)).in_group("Out"),
    ParamDesc::new(WIDTH, "width", "Width", 0.0, 200.0, 100.0, Unit::Percent).in_group("Out"),
    ParamDesc::new(PAN, "pan", "Pan", -100.0, 100.0, 0.0, Unit::Percent).in_group("Out"),
];

/// The board's readout: In's level (dB), whether its gate is open, Out's level each side.
pub const IN_LEVEL: usize = 0;
pub const GATE_OPEN: usize = 1;
pub const OUT_LEFT: usize = 2;
pub const OUT_RIGHT: usize = 3;
/// What In's gate takes off now (dB, 0 or below; 0 while it is off).
pub const GATE_GAIN: usize = 4;
/// Then, for each node in the order it plays, In and Out too: its id, the peak of what
/// comes into it and of each of its outputs (dB), as `ports` reads them.
const PORTS: usize = 5;
const PER_NODE: usize = 4;

/// The ports' levels a board's readout holds: each node's id, the peak in, the peaks out (dB).
pub fn ports(r: &Readout) -> Vec<(u32, [f32; 3])> {
    let mut found = Vec::new();
    let mut at = PORTS;
    while at + PER_NODE <= r.len() {
        found.push((r.get(at) as u32, [r.get(at + 1), r.get(at + 2), r.get(at + 3)]));
        at += PER_NODE;
    }
    found
}

/// A node's value as the board numbers it, and its light's.
pub const NODE_SHIFT: u32 = 12;
pub const ON: u32 = (1 << NODE_SHIFT) - 1;

pub fn node_param(node: u32, value: u32) -> u32 {
    (node << NODE_SHIFT) | value
}

pub mod split {
    use super::{ParamDesc, Unit};
    pub const MODE: u32 = 0;
    pub const CROSSOVER: u32 = 1;
    pub const SLOPE: u32 = 2;
    pub const BALANCE: u32 = 3;
    pub const MODES: &[&str] = &["Copy", "Frequency", "Left / Right", "Mid / Side"];
    pub const SLOPES: &[&str] = &["12 dB/oct", "24 dB/oct"];
    pub const PARAMS: &[ParamDesc] = &[
        ParamDesc::new(MODE, "mode", "Mode", 0.0, 3.0, 0.0, Unit::Choice(MODES)),
        ParamDesc::new(CROSSOVER, "crossover", "Crossover", 60.0, 8000.0, 800.0, Unit::Hz),
        ParamDesc::new(SLOPE, "slope", "Slope", 0.0, 1.0, 1.0, Unit::Choice(SLOPES)),
        ParamDesc::new(BALANCE, "balance", "Balance", -100.0, 100.0, 0.0, Unit::Percent),
    ];
}

pub mod mix {
    use super::{ParamDesc, Unit};
    /// Input `n`'s (0 to 3) level, pan and polarity; the output's level.
    pub const fn level(n: u32) -> u32 {
        3 * n
    }
    pub const fn pan(n: u32) -> u32 {
        3 * n + 1
    }
    pub const fn polarity(n: u32) -> u32 {
        3 * n + 2
    }
    pub const OUTPUT: u32 = 12;
    const fn input(n: u32, names: [&'static str; 3], group: &'static str) -> [ParamDesc; 3] {
        [
            ParamDesc::new(level(n), names[0], "Level", -60.0, 12.0, 0.0, Unit::Db).in_group(group),
            ParamDesc::new(pan(n), names[1], "Pan", -100.0, 100.0, 0.0, Unit::Percent).in_group(group),
            ParamDesc::new(polarity(n), names[2], "Invert", 0.0, 1.0, 0.0, Unit::Toggle).in_group(group),
        ]
    }
    const A: [ParamDesc; 3] = input(0, ["level_1", "pan_1", "invert_1"], "Input 1");
    const B: [ParamDesc; 3] = input(1, ["level_2", "pan_2", "invert_2"], "Input 2");
    const C: [ParamDesc; 3] = input(2, ["level_3", "pan_3", "invert_3"], "Input 3");
    const D: [ParamDesc; 3] = input(3, ["level_4", "pan_4", "invert_4"], "Input 4");
    pub const PARAMS: &[ParamDesc] = &[
        A[0],
        A[1],
        A[2],
        B[0],
        B[1],
        B[2],
        C[0],
        C[1],
        C[2],
        D[0],
        D[1],
        D[2],
        ParamDesc::new(OUTPUT, "level", "Level", -24.0, 12.0, 0.0, Unit::Db),
    ];
}

/// Passes its input: what a Split's or a Mix's `Builtin::make` gives, as the board runs them
/// itself.
struct Through;

impl Fx for Through {
    fn prepare(&mut self, _: f64, _: usize) {}
    fn process(&mut self, _: &mut [f32], _: &mut [f32]) {}
    fn reset(&mut self) {}
    fn set_param(&mut self, _: u32, _: f64) {}
}

/// The nodes only a board has: not offered in the chooser.
pub const NODES: &[Builtin] = &[
    Builtin { name: "split", title: "Split", params: split::PARAMS, make: || Box::new(Through) },
    Builtin { name: "mix", title: "Mix", params: mix::PARAMS, make: || Box::new(Through) },
];

/// What a node runs.
pub enum Part {
    Fx(Box<dyn Fx>),
    Split,
    Mix,
    /// A node that could not be made (a plug-in that is missing): it passes what comes in.
    Missing,
}

/// A node as the board is given it: its values already set, its file taken.
pub struct NodeSpec {
    pub id: u32,
    pub part: Part,
    pub on: bool,
    /// Its values (split's and mix's; an fx has had its own set already).
    pub values: Vec<(u32, f64)>,
}

/// The graph: In is node 0 and Out node 1; `order` runs each node after those feeding it.
pub struct Spec {
    pub nodes: Vec<NodeSpec>,
    /// (from, output, to, input).
    pub cables: Vec<(u32, u8, u32, u8)>,
    pub order: Vec<u32>,
}

const IN: u32 = 0;
const OUT: u32 = 1;

/// A stereo delay line holding back a cable's way.
struct Line {
    l: Vec<f32>,
    r: Vec<f32>,
    at: usize,
    frames: usize,
}

impl Line {
    fn new(most: usize) -> Self {
        Line { l: vec![0.0; most + 1], r: vec![0.0; most + 1], at: 0, frames: 0 }
    }

    /// Adds `l`, `r` held back by `frames`, into `to`.
    fn add(&mut self, from: [&[f32]; 2], to: [&mut [f32]; 2]) {
        let [tl, tr] = to;
        if self.frames == 0 {
            tl.iter_mut().zip(from[0]).for_each(|(t, x)| *t += x);
            tr.iter_mut().zip(from[1]).for_each(|(t, x)| *t += x);
            return;
        }
        let len = self.l.len();
        for (k, (a, b)) in tl.iter_mut().zip(tr.iter_mut()).enumerate() {
            self.l[self.at] = from[0][k];
            self.r[self.at] = from[1][k];
            let back = (self.at + len - self.frames) % len;
            *a += self.l[back];
            *b += self.r[back];
            self.at = (self.at + 1) % len;
        }
    }

    fn clear(&mut self) {
        self.l.fill(0.0);
        self.r.fill(0.0);
        self.at = 0;
    }
}

struct Cable {
    /// Index of the node it comes from, and the output.
    from: usize,
    out: usize,
    input: usize,
    line: Line,
}

struct Running {
    id: u32,
    part: Part,
    values: Vec<f64>,
    on: Glide,
    latency: usize,
    /// What arrives, per input (a Mix has four), and what it gives, per output.
    ins: Vec<[Vec<f32>; 2]>,
    outs: Vec<[Vec<f32>; 2]>,
    cables: Vec<Cable>,
    /// The way it passes while off, held back by its latency.
    dry: Line,
    /// A Split's crossover: four sections a side.
    filters: [[Svf; 4]; 2],
    coefs: (Coefs, Coefs),
    /// When it arrives at its input, and leaves, frames after In.
    arrives: usize,
    /// The peaks of what came in (all inputs) and of each output, falling between blocks:
    /// the board draws the sound going through its ports.
    peaks: [f32; 3],
}

impl Running {
    fn value(&self, id: u32) -> f64 {
        self.values.get(id as usize).copied().unwrap_or(0.0)
    }

    /// The peak of `bufs` over the first `n` samples.
    fn peak(bufs: &[[Vec<f32>; 2]], n: usize) -> f32 {
        bufs.iter().flat_map(|[l, r]| l[..n].iter().chain(&r[..n])).fold(0.0f32, |m, x| m.max(x.abs()))
    }

    fn measure_in(&mut self, n: usize) {
        self.peaks[0] = Self::peak(&self.ins, n).max(self.peaks[0] * FALL);
    }

    fn measure_out(&mut self, n: usize) {
        for (k, out) in self.outs.iter().enumerate().take(2) {
            self.peaks[1 + k] = Self::peak(std::slice::from_ref(out), n).max(self.peaks[1 + k] * FALL);
        }
    }
}

/// How much a port's peak keeps from one block to the next.
const FALL: f32 = 0.9;

pub struct Board {
    rate: f64,
    block: usize,
    values: [f64; 9],
    /// In first, Out last, the rest in their order.
    nodes: Vec<Running>,
    gate: Gate,
    gate_on: Glide,
    /// Scratch for a node's light as it fades through a block.
    fade: Vec<f32>,
    in_gain: Glide,
    out_level: Glide,
    latency: usize,
    level: (f32, f32, f32),
    readout: Arc<Readout>,
}

impl Board {
    pub fn new(spec: Spec) -> Self {
        let mut parts: Vec<NodeSpec> = spec.nodes;
        let mut nodes = Vec::new();
        for id in &spec.order {
            let (part, on, given) = match *id {
                IN | OUT => (Part::Missing, true, Vec::new()),
                id => match parts.iter().position(|n| n.id == id) {
                    Some(at) => {
                        let n = parts.swap_remove(at);
                        (n.part, n.on, n.values)
                    }
                    None => continue,
                },
            };
            let defaults: &[ParamDesc] = match part {
                Part::Split => split::PARAMS,
                Part::Mix => mix::PARAMS,
                _ => &[],
            };
            let mut values: Vec<f64> = defaults.iter().map(|p| p.default).collect();
            for (k, v) in given {
                if let Some(slot) = values.get_mut(k as usize) {
                    *slot = v;
                }
            }
            let inputs = if matches!(part, Part::Mix) { 4 } else { 1 };
            let outputs = if matches!(part, Part::Split) { 2 } else { 1 };
            nodes.push(Running {
                id: *id,
                part,
                values,
                on: Glide::new(if on { 1.0 } else { 0.0 }),
                latency: 0,
                ins: (0..inputs).map(|_| [Vec::new(), Vec::new()]).collect(),
                outs: (0..outputs).map(|_| [Vec::new(), Vec::new()]).collect(),
                cables: Vec::new(),
                dry: Line::new(0),
                filters: [[Svf::default(); 4]; 2],
                coefs: (Coefs::THROUGH, Coefs::THROUGH),
                arrives: 0,
                peaks: [0.0; 3],
            });
        }
        let index = |id: u32| nodes.iter().position(|n| n.id == id);
        let mut wiring = Vec::new();
        for (from, out, to, input) in spec.cables {
            if let (Some(f), Some(t)) = (index(from), index(to)) {
                wiring.push((t, Cable { from: f, out: out as usize, input: input as usize, line: Line::new(0) }));
            }
        }
        for (t, cable) in wiring {
            if cable.from < t && cable.out < nodes[cable.from].outs.len() && cable.input < nodes[t].ins.len() {
                nodes[t].cables.push(cable);
            }
        }
        let values = std::array::from_fn(|i| PARAMS[i].default);
        let mut b = Board {
            rate: 48_000.0,
            block: 0,
            values,
            nodes,
            gate: Gate::default(),
            gate_on: Glide::new(0.0),
            fade: Vec::new(),
            in_gain: Glide::new(1.0),
            out_level: Glide::new(1.0),
            latency: 0,
            level: (0.0, 0.0, 0.0),
            readout: Arc::new(Readout::new(PORTS, 0)),
        };
        b.readout = Arc::new(Readout::new(PORTS + PER_NODE * b.nodes.len(), 0));
        b.gate.set_param(gate::RANGE, -80.0);
        b
    }

    /// In straight to Out.
    pub fn empty() -> Self {
        Board::new(Spec { nodes: Vec::new(), cables: vec![(IN, 0, OUT, 0)], order: vec![IN, OUT] })
    }

    /// Each node's readout, for its picture on the board.
    pub fn readouts(&self) -> Vec<(u32, Arc<Readout>)> {
        self.nodes
            .iter()
            .filter_map(|n| match &n.part {
                Part::Fx(fx) => fx.readout().map(|r| (n.id, r)),
                _ => None,
            })
            .collect()
    }

    fn split_coefs(&mut self, at: usize) {
        let n = &self.nodes[at];
        let (hz, q) =
            (n.value(split::CROSSOVER), if n.value(split::SLOPE) >= 0.5 { std::f64::consts::FRAC_1_SQRT_2 } else { 0.5 });
        let coefs =
            (Coefs::new(FilterKind::Lowpass, hz, q, 0.0, self.rate), Coefs::new(FilterKind::Highpass, hz, q, 0.0, self.rate));
        self.nodes[at].coefs = coefs;
    }

    /// When each node's sound arrives and leaves, and how far each cable holds its way
    /// back so that the ways meeting at an input meet in time.
    fn align(&mut self) {
        for t in 0..self.nodes.len() {
            let arrives =
                self.nodes[t].cables.iter().map(|c| self.nodes[c.from].arrives + self.nodes[c.from].latency).max().unwrap_or(0);
            let leaves: Vec<usize> =
                self.nodes[t].cables.iter().map(|c| self.nodes[c.from].arrives + self.nodes[c.from].latency).collect();
            let node = &mut self.nodes[t];
            node.arrives = arrives;
            for (c, leaves) in node.cables.iter_mut().zip(leaves) {
                c.line.frames = (arrives - leaves).min(c.line.l.len() - 1);
            }
            node.dry.frames = node.latency.min(node.dry.l.len() - 1);
        }
        let out = self.nodes.len() - 1;
        self.latency = self.nodes[out].arrives;
    }

    fn update_gate(&mut self) {
        self.gate.set_param(gate::THRESHOLD, self.values[GATE_THRESHOLD as usize]);
        self.gate.set_param(gate::RELEASE, self.values[GATE_RELEASE as usize]);
    }

    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let last = self.nodes.len() - 1;
        // In: its channels, its gain, its gate.
        {
            let chans = self.values[IN_CHANNELS as usize].round() as usize;
            let mut level = 0.0f32;
            let [ol, or] = &mut self.nodes[0].outs[0];
            for k in 0..n {
                let (a, b) = (l[k], r[k]);
                let (a, b) = match chans {
                    0 => (0.5 * (a + b), 0.5 * (a + b)),
                    2 => (a, a),
                    3 => (b, b),
                    _ => (a, b),
                };
                let g = self.in_gain.next();
                ol[k] = g * a;
                or[k] = g * b;
                level = level.max(ol[k].abs()).max(or[k].abs());
            }
            self.level.0 = level.max(self.level.0 * 0.9);
            let (gl, gr) = (&mut ol[..n], &mut or[..n]);
            if self.gate_on.now > 0.0 || !self.gate_on.still() {
                // The gate's own, faded in and out so that a switch does not click.
                let (sl, sr) = (&mut l[..n], &mut r[..n]);
                sl.copy_from_slice(gl);
                sr.copy_from_slice(gr);
                self.gate.process(sl, sr);
                for k in 0..n {
                    let wet = self.gate_on.next();
                    gl[k] += wet * (sl[k] - gl[k]);
                    gr[k] += wet * (sr[k] - gr[k]);
                }
            }
        }
        self.nodes[0].measure_out(n);
        for t in 1..self.nodes.len() {
            // What arrives: every cable in, summed per input.
            let (done, rest) = self.nodes.split_at_mut(t);
            let node = &mut rest[0];
            for input in node.ins.iter_mut() {
                input[0][..n].fill(0.0);
                input[1][..n].fill(0.0);
            }
            for c in node.cables.iter_mut() {
                let src = &done[c.from].outs[c.out];
                let [il, ir] = &mut node.ins[c.input];
                c.line.add([&src[0][..n], &src[1][..n]], [&mut il[..n], &mut ir[..n]]);
            }
            node.measure_in(n);
            if t == last {
                break;
            }
            // How far it is on through the block: all, none, or on its way.
            let (on_from, steady) = (node.on.now, node.on.still());
            let fade = &mut self.fade[..n];
            fade.iter_mut().for_each(|f| *f = node.on.next());
            let full = steady && on_from >= 1.0;
            let none = steady && on_from <= 0.0;
            match &mut node.part {
                Part::Fx(fx) => {
                    let ([il, ir], [ol, or]) = (&node.ins[0], &mut node.outs[0]);
                    ol[..n].copy_from_slice(&il[..n]);
                    or[..n].copy_from_slice(&ir[..n]);
                    if !none {
                        fx.process(&mut ol[..n], &mut or[..n]);
                    }
                    // The way in, held back as the fx holds it, kept going while on so that
                    // switching off meets it in time.
                    let (dl, dr) = (&mut l[..n], &mut r[..n]);
                    dl.fill(0.0);
                    dr.fill(0.0);
                    node.dry.add([&il[..n], &ir[..n]], [&mut *dl, &mut *dr]);
                    if !full {
                        for k in 0..n {
                            let w = fade[k];
                            ol[k] = dl[k] + w * (ol[k] - dl[k]);
                            or[k] = dr[k] + w * (or[k] - dr[k]);
                        }
                    }
                }
                Part::Missing => {
                    let ([il, ir], [ol, or]) = (&node.ins[0], &mut node.outs[0]);
                    ol[..n].copy_from_slice(&il[..n]);
                    or[..n].copy_from_slice(&ir[..n]);
                }
                Part::Split => {
                    let mode = node.values[split::MODE as usize].round() as usize;
                    let balance = (node.values[split::BALANCE as usize] / 100.0) as f32;
                    let (ga, gb) = ((1.0 - balance).min(1.0), (1.0 + balance).min(1.0));
                    let steep = node.values[split::SLOPE as usize] >= 0.5;
                    let off = node.on.now < 0.5;
                    let (ga, gb) = if off { (1.0, 1.0) } else { (ga, gb) };
                    let [il, ir] = &node.ins[0];
                    let (a, b) = node.outs.split_at_mut(1);
                    let ([al, ar], [bl, br]) = (&mut a[0], &mut b[0]);
                    for k in 0..n {
                        let (x, y) = (il[k], ir[k]);
                        let ((p, q), (u, v)) = match if off { 0 } else { mode } {
                            1 => {
                                let (lo, hi) = (&node.coefs.0, &node.coefs.1);
                                let [fl, fr] = &mut node.filters;
                                let low = |f: &mut [Svf; 4], s: f32| {
                                    let s = f[0].tick(lo, s);
                                    if steep { f[1].tick(lo, s) } else { s }
                                };
                                let (pl, pr) = (low(fl, x), low(fr, y));
                                let high = |f: &mut [Svf; 4], s: f32| {
                                    let s = f[2].tick(hi, s);
                                    if steep { f[3].tick(hi, s) } else { -s }
                                };
                                ((pl, pr), (high(fl, x), high(fr, y)))
                            }
                            2 => ((x, 0.0), (0.0, y)),
                            3 => {
                                let (m, s) = (0.5 * (x + y), 0.5 * (x - y));
                                ((m, m), (s, -s))
                            }
                            _ => ((x, y), (x, y)),
                        };
                        al[k] = ga * p;
                        ar[k] = ga * q;
                        bl[k] = gb * u;
                        br[k] = gb * v;
                    }
                }
                Part::Mix => {
                    let off = node.on.now < 0.5;
                    let out_gain = if off { 1.0 } else { db_to_gain(node.values[mix::OUTPUT as usize]) };
                    let [ol, or] = &mut node.outs[0];
                    ol[..n].fill(0.0);
                    or[..n].fill(0.0);
                    for (i, [il, ir]) in node.ins.iter().enumerate() {
                        let (gain, pan, flip) = if off {
                            (1.0, 0.0, 1.0)
                        } else {
                            let i = i as u32;
                            let flip = if node.values[mix::polarity(i) as usize] >= 0.5 { -1.0 } else { 1.0 };
                            (
                                db_to_gain(node.values[mix::level(i) as usize]),
                                (node.values[mix::pan(i) as usize] / 100.0) as f32,
                                flip,
                            )
                        };
                        let (gl, gr) =
                            (out_gain * flip * gain * (1.0 - pan).min(1.0), out_gain * flip * gain * (1.0 + pan).min(1.0));
                        for k in 0..n {
                            ol[k] += gl * il[k];
                            or[k] += gr * ir[k];
                        }
                    }
                }
            }
            node.measure_out(n);
        }
        // Out: its channels, width, pan and level.
        let chans = self.values[OUT_CHANNELS as usize].round() as usize;
        let width = (self.values[WIDTH as usize] / 100.0) as f32;
        let pan = (self.values[PAN as usize] / 100.0) as f32;
        let (pl, pr) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
        let [il, ir] = &self.nodes[last].ins[0];
        let (mut peak_l, mut peak_r) = (0.0f32, 0.0f32);
        for k in 0..n {
            let (a, b) = match (chans, width == 1.0) {
                // As it came: so that a board of nothing switched on is the sound, sample for sample.
                (0, true) => (il[k], ir[k]),
                (0, false) => {
                    let (m, s) = (0.5 * (il[k] + ir[k]), 0.5 * width * (il[k] - ir[k]));
                    (m + s, m - s)
                }
                _ => (0.5 * (il[k] + ir[k]), 0.5 * (il[k] + ir[k])),
            };
            let g = self.out_level.next();
            l[k] = g * pl * a;
            r[k] = g * pr * b;
            peak_l = peak_l.max(l[k].abs());
            peak_r = peak_r.max(r[k].abs());
        }
        self.level.1 = peak_l.max(self.level.1 * 0.9);
        self.level.2 = peak_r.max(self.level.2 * 0.9);
    }
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-10).log10()
}

impl Fx for Board {
    fn prepare(&mut self, rate: f64, max_block: usize) {
        self.rate = rate;
        self.block = max_block.max(1);
        self.fade = vec![0.0; self.block];
        self.gate.prepare(rate, max_block);
        self.update_gate();
        for g in [&mut self.gate_on, &mut self.in_gain, &mut self.out_level] {
            g.prepare(rate);
        }
        let mut most = 0;
        for t in 0..self.nodes.len() {
            let node = &mut self.nodes[t];
            node.on.prepare(rate);
            if let Part::Fx(fx) = &mut node.part {
                fx.prepare(rate, max_block);
                node.latency = fx.latency();
            }
            most += node.latency;
            for buf in node.ins.iter_mut().chain(node.outs.iter_mut()) {
                *buf = [vec![0.0; self.block], vec![0.0; self.block]];
            }
            node.dry = Line::new(node.latency);
            if matches!(node.part, Part::Split) {
                self.split_coefs(t);
            }
        }
        // Lines long enough for any way to be held back by all the latency there is.
        for node in &mut self.nodes {
            for c in &mut node.cables {
                c.line = Line::new(most);
            }
        }
        self.align();
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let block = self.block.max(1);
        let mut at = 0;
        while at < l.len() {
            let end = (at + block).min(l.len());
            let (a, b) = (&mut l[at..end], &mut r[at..end]);
            self.run(a, b);
            at = end;
        }
        self.readout.set(IN_LEVEL, db(self.level.0));
        self.readout.set(
            GATE_OPEN,
            if self.values[GATE as usize] >= 0.5 { self.gate.readout().map_or(1.0, |r| r.get(gate::OPEN)) } else { 1.0 },
        );
        self.readout.set(OUT_LEFT, db(self.level.1));
        self.readout.set(OUT_RIGHT, db(self.level.2));
        let gain = match self.values[GATE as usize] >= 0.5 {
            true => self.gate.readout().map_or(0.0, |r| r.get(gate::GAIN)),
            false => 0.0,
        };
        self.readout.set(GATE_GAIN, gain);
        for (i, node) in self.nodes.iter().enumerate() {
            let at = PORTS + PER_NODE * i;
            self.readout.set(at, node.id as f32);
            for k in 0..3 {
                self.readout.set(at + 1 + k, db(node.peaks[k]));
            }
        }
    }

    fn latency(&self) -> usize {
        self.latency
    }

    fn tail(&self) -> f64 {
        self.nodes.iter().map(|n| if let Part::Fx(fx) = &n.part { fx.tail() } else { 0.0 }).sum()
    }

    // A plug-in node takes what was set on it while nothing plays.
    fn idle(&mut self) {
        for node in &mut self.nodes {
            if let Part::Fx(fx) = &mut node.part {
                fx.idle();
            }
        }
    }

    fn reset(&mut self) {
        self.gate.reset();
        for g in [&mut self.gate_on, &mut self.in_gain, &mut self.out_level] {
            g.snap();
        }
        for node in &mut self.nodes {
            if let Part::Fx(fx) = &mut node.part {
                fx.reset();
            }
            node.on.snap();
            node.dry.clear();
            node.filters = [[Svf::default(); 4]; 2];
            for c in &mut node.cables {
                c.line.clear();
            }
        }
        self.level = (0.0, 0.0, 0.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let node = id >> NODE_SHIFT;
        if node == 0 {
            if let Some(v) = self.values.get_mut(id as usize) {
                *v = value;
            }
            match id {
                IN_GAIN => self.in_gain.set(db_to_gain(value)),
                GATE => self.gate_on.set(if value >= 0.5 { 1.0 } else { 0.0 }),
                GATE_THRESHOLD | GATE_RELEASE => self.update_gate(),
                OUT_LEVEL => self.out_level.set(db_to_gain(value)),
                _ => {}
            }
            return;
        }
        let value_id = id & ON;
        let Some(at) = self.nodes.iter().position(|n| n.id == node) else { return };
        if value_id == ON {
            self.nodes[at].on.set(if value >= 0.5 { 1.0 } else { 0.0 });
            return;
        }
        let n = &mut self.nodes[at];
        match &mut n.part {
            Part::Fx(fx) => fx.set_param(value_id, value),
            Part::Split | Part::Mix => {
                if let Some(v) = n.values.get_mut(value_id as usize) {
                    *v = value;
                }
                if matches!(n.part, Part::Split) && matches!(value_id, split::CROSSOVER | split::SLOPE) {
                    self.split_coefs(at);
                }
            }
            Part::Missing => {}
        }
    }

    fn transport(&mut self, transport: &crate::midi::Transport) {
        for node in &mut self.nodes {
            if let Part::Fx(fx) = &mut node.part {
                fx.transport(transport);
            }
        }
    }

    fn readout(&self) -> Option<Arc<Readout>> {
        Some(self.readout.clone())
    }

    fn node_readouts(&self) -> Vec<(u32, Arc<Readout>)> {
        self.readouts()
    }
}
