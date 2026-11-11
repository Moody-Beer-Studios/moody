//! Fake project data for the feel spike: synthetic peak pyramids and a grid of items.

/// Peaks per second at mip level 0.
pub const BASE_RATE: f64 = 1000.0;
pub const SOURCE_LEN: f64 = 60.0;
pub const BEAT: f64 = 0.5; // 120 bpm
pub const BAR: f64 = 2.0;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> f32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// Min/max pyramid of one audio source. Level n has BASE_RATE / 2^n peaks per second.
pub struct Source {
    pub mips: Vec<Vec<(f32, f32)>>,
}

impl Source {
    pub fn synth(kind: usize) -> Self {
        let mut rng = Rng::new(kind as u64 + 17);
        let n = (SOURCE_LEN * BASE_RATE) as usize;
        let mut base = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / BASE_RATE;
            let beat = (t / BEAT) as usize;
            let ph = ((t / BEAT) % 1.0) as f32;
            let ph8 = ((t / (BEAT / 2.0)) % 1.0) as f32;
            let a = match kind % 8 {
                0 => if beat % 2 == 0 { (-ph * 9.0).exp() } else { 0.02 },
                1 => if beat % 2 == 1 { 0.9 * (-ph * 7.0).exp() } else { 0.03 },
                2 => 0.12 + 0.4 * (-ph8 * 5.0).exp(),
                3 => 0.45 + 0.3 * (-(((t / (BEAT * 2.0)) % 1.0) as f32) * 2.5).exp(),
                4 => if (t / (BEAT / 2.0)) as usize % 8 == 7 { 0.08 } else { 0.35 + 0.45 * (-ph8 * 2.5).exp() },
                5 => {
                    let p = ((t / 4.0) % 1.0) as f32;
                    if p < 0.75 { (p / 0.75 * std::f32::consts::PI).sin().powf(0.6) * 0.8 } else { 0.01 }
                }
                6 => 0.25 + 0.2 * ((t * 0.4) as f32).sin().abs(),
                _ => 0.3,
            };
            base.push((-a * (0.55 + 0.45 * rng.next()), a * (0.55 + 0.45 * rng.next())));
        }
        let mut mips = vec![base];
        while mips.last().unwrap().len() > 8 {
            let prev = mips.last().unwrap();
            let next = prev
                .chunks(2)
                .map(|c| (c.iter().map(|p| p.0).fold(0.0, f32::min), c.iter().map(|p| p.1).fold(0.0, f32::max)))
                .collect();
            mips.push(next);
        }
        Self { mips }
    }

    /// Min/max of the source between two times, read from the coarsest level that still
    /// resolves the span (so a screen column costs at most three lookups at any zoom).
    pub fn range(&self, t0: f64, t1: f64) -> (f32, f32) {
        let t0 = t0.max(0.0);
        let per_col = ((t1 - t0).max(1e-9)) * BASE_RATE;
        let level = (per_col.log2().floor().max(0.0) as usize).min(self.mips.len() - 1);
        let rate = BASE_RATE / (1u64 << level) as f64;
        let m = &self.mips[level];
        let i0 = ((t0 * rate) as usize).min(m.len() - 1);
        let i1 = ((t1 * rate) as usize).min(m.len() - 1).max(i0);
        let mut lo = 0.0f32;
        let mut hi = 0.0f32;
        for p in &m[i0..=i1] {
            lo = lo.min(p.0);
            hi = hi.max(p.1);
        }
        (lo, hi)
    }
}

#[derive(Clone, Copy)]
pub struct Item {
    pub start: f64,
    pub len: f64,
    pub offset: f64,
    pub source: usize,
    pub fade_in: f64,
    pub fade_out: f64,
    pub gain: f32,
}

impl Item {
    pub fn end(&self) -> f64 {
        self.start + self.len
    }
}

pub struct Track {
    pub name: String,
    pub color: [u8; 3],
    pub items: Vec<Item>,
}

pub struct Project {
    pub sources: Vec<Source>,
    pub tracks: Vec<Track>,
}

pub const PALETTE: [[u8; 3]; 6] = [
    [0xf0, 0x87, 0x6a],
    [0x6a, 0xa9, 0xf2],
    [0xe3, 0xbd, 0x55],
    [0xa6, 0x90, 0xf2],
    [0x56, 0xc7, 0xb6],
    [0xe8, 0x89, 0xb6],
];

impl Project {
    /// 100 tracks × 20 items = 2 000 items, the load named in budget B-3.
    pub fn fake(tracks: usize, items_per_track: usize) -> Self {
        let sources: Vec<Source> = (0..8).map(Source::synth).collect();
        let names = ["Kick", "Snare", "Hats", "Bass", "Gtr", "Vox", "Pad", "Room"];
        let mut rng = Rng::new(42);
        let tracks = (0..tracks)
            .map(|t| {
                let source = t % 8;
                let mut pos = if rng.next() > 0.5 { BAR } else { 0.0 };
                let items = (0..items_per_track)
                    .map(|_| {
                        let len = BAR * (2 + (rng.next() * 6.0) as usize) as f64;
                        let offset = (rng.next() as f64 * (SOURCE_LEN - len) / BAR).floor() * BAR;
                        let item = Item { start: pos, len, offset, source, fade_in: 0.05, fade_out: 0.15, gain: 1.0 };
                        pos += len + if rng.next() > 0.6 { BAR } else { 0.0 };
                        item
                    })
                    .collect();
                Track { name: format!("{} {}", names[source], t / 8 + 1), color: PALETTE[t % PALETTE.len()], items }
            })
            .collect();
        Self { sources, tracks }
    }

    pub fn end(&self) -> f64 {
        self.tracks.iter().flat_map(|t| t.items.iter()).map(Item::end).fold(0.0, f64::max)
    }
}
