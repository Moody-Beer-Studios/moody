//! The second version's numbers: what was measured of a recorded grand (the Salamander's Yamaha
//! C5), key by key, and found by rendering the model against it until the two agreed. Only
//! numbers: no recording is in Moody. `fitted.txt` is written by the fit, never by hand.
use std::sync::OnceLock;

/// A partial of a key: how loud it starts beside the smooth voicing, how fast its first stage
/// fades, and the afterglow that outlasts it, with its level beside the start.
#[derive(Clone, Copy)]
pub(super) struct Partial {
    pub gain_db: f64,
    pub fast_db_s: f64,
    /// The afterglow: its fade and its level beside the start. None where it lies too far under the
    /// key's other partials and afterglows to be heard: that saves its mode.
    pub glow: Option<Glow>,
    /// A strong partial's further parts, each a `Glow` with its own distance in pitch: with the
    /// first stage and `glow` they add up to the recorded partial's course, its beats and dips.
    pub more: [Option<Glow>; 2],
}
impl Partial {
    /// The parts beside the first stage.
    pub fn parts(&self) -> impl Iterator<Item = Glow> {
        self.glow.into_iter().chain(self.more.into_iter().flatten())
    }

    /// Pitch offset in Hz of the strongest component two seconds into a held note.
    /// The fit matched levels, so even a good fit can settle over a semitone away.
    pub fn sustain_offset(&self) -> f64 {
        const SECONDS: f64 = 2.;
        let mut loudest = -SECONDS * self.fast_db_s;
        let mut offset = 0.;
        for part in self.parts() {
            let level = part.db - SECONDS * part.slow_db_s;
            if level > loudest {
                loudest = level;
                offset = part.apart_hz.unwrap_or(0.);
            }
        }
        offset
    }

    /// Fitted part by part: then the first stage is one clean fade, the wires alike.
    pub fn exact(&self) -> bool {
        self.glow.is_some_and(|g| g.apart_hz.is_some())
    }
}
#[derive(Clone, Copy)]
pub(super) struct Glow {
    pub slow_db_s: f64,
    pub db: f64,
    /// How far the afterglow lies from the first stage in pitch, Hz: the two beat, and where they
    /// are as loud and opposed the partial dips, as a recorded one does. None: the key's own split.
    pub apart_hz: Option<f64>,
    /// Starts against the first stage: the two cancel at the start and part from there.
    pub opposed: bool,
}
/// A line of the recorded note between its partials (in the bass: two partials' sum near a
/// resonance along the wire), rung by the blow.
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub hz: f64,
    pub gain_db: f64,
    pub fade_db_s: f64,
}
#[derive(Default)]
pub(super) struct Key {
    /// Of the wires as recorded; 0 where too few partials could be told apart: the scale's own then.
    pub inharmonicity: f64,
    /// The power of the blow's speed the key answers with, around a medium touch.
    pub touch: f64,
    /// The dB a softer blow loses of the partials from 2.8 kHz up, for each dB it is slower than the blow the
    /// partials were measured at.
    pub soft: f64,
    pub partials: Vec<Partial>,
    pub lines: Vec<Line>,
    /// The body's answer to the blow per band: the gain of its burst and of its fade.
    pub thump: Vec<(usize, [f64; 2])>,
}
/// A band of the thump, the same for every key: how fast the burst and the fade die, and how
/// alike the two sides sound in it.
#[derive(Clone, Copy)]
pub(super) struct Band {
    pub burst_db_s: f64,
    pub fade_db_s: f64,
    pub likeness: f64,
}
pub(super) const BANDS: usize = 34;
pub(super) struct Fitted {
    keys: Vec<Key>,
    pub bands: [Band; BANDS],
}
impl Fitted {
    pub fn key(&self, midi: u8) -> &Key {
        &self.keys[usize::from(midi.clamp(21, 108) - 21)]
    }
}

/// Read once, off the audio thread: a Piano is built in `prepare`.
pub(super) fn fitted() -> &'static Fitted {
    static FITTED: OnceLock<Fitted> = OnceLock::new();
    FITTED.get_or_init(|| {
        #[cfg(feature = "fit")]
        if let Some(text) = std::env::var("MOODY_PIANO_FITTED").ok().and_then(|path| std::fs::read_to_string(path).ok()) {
            return parse(&text);
        }
        parse(include_str!("fitted.txt"))
    })
}

fn parse(text: &str) -> Fitted {
    let gain = |v: &str| if v == "-" { 0. } else { 10f64.powf(v.parse::<f64>().unwrap_or(-200.) / 20.) };
    let mut keys: Vec<Key> = vec![];
    let mut bands = [Band { burst_db_s: 300., fade_db_s: 40., likeness: 0.5 }; BANDS];
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let kind = words.next().unwrap_or("#");
        let w: Vec<&str> = words.collect();
        let n = |i: usize| w.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.);
        match (kind, keys.last_mut()) {
            ("b", _) if (n(0) as usize) < BANDS => {
                bands[n(0) as usize] = Band { burst_db_s: n(1), fade_db_s: n(2), likeness: n(3) };
            }
            ("k", _) => keys.push(Key { inharmonicity: n(1), touch: n(2), soft: n(3), ..Key::default() }),
            ("p", Some(k)) => {
                // A fade written negative: that part starts against the first stage.
                let part = |i: usize| {
                    (w.len() >= i + 2).then(|| Glow {
                        slow_db_s: n(i).abs(),
                        db: n(i + 1),
                        apart_hz: (w.len() >= i + 3).then(|| n(i + 2)),
                        opposed: n(i) < 0.,
                    })
                };
                k.partials.push(Partial { gain_db: n(0), fast_db_s: n(1), glow: part(2), more: [part(5), part(8)] });
            }
            ("x", Some(k)) => k.lines.push(Line { hz: n(0), gain_db: n(1), fade_db_s: n(2) }),
            ("t", Some(k)) if (n(0) as usize) < BANDS => k.thump.push((n(0) as usize, [gain(w[1]), gain(w[2])])),
            _ => {}
        }
    }
    Fitted { keys, bands }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_its_partials_and_the_numbers_are_within_reason() {
        let f = fitted();
        assert_eq!(f.keys.len(), 88);
        for (i, k) in f.keys.iter().enumerate() {
            assert!(!k.partials.is_empty(), "key {}", i + 21);
            assert!(
                (k.inharmonicity == 0. || (1e-5..0.02).contains(&k.inharmonicity)) && (0.8..=2.1).contains(&k.touch),
                "key {}",
                i + 21
            );
            assert!(
                k.partials
                    .iter()
                    .all(|p| p.gain_db.abs() <= 50. && p.fast_db_s > 0. && p.parts().all(|g| g.slow_db_s > 0. && g.db <= 12.)),
                "key {}",
                i + 21
            );
            assert!(k.lines.iter().all(|l| l.hz > 20. && l.hz < 16000. && l.gain_db < 0. && l.fade_db_s > 0.), "key {}", i + 21);
            assert!(k.thump.iter().all(|(_, g)| g[0] <= 10. && g[1] <= 10.), "key {}", i + 21);
        }
        // The bass has lines between its partials, the treble none.
        assert!(!f.key(21).lines.is_empty() && f.key(96).lines.is_empty());
        assert!(f.bands.iter().all(|b| b.burst_db_s > b.fade_db_s && (0. ..1.).contains(&b.likeness)));
    }
}
