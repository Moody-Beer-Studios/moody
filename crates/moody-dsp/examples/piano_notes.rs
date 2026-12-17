//! Scratch: renders single piano notes to 32-bit float WAVs, for scoring against recordings.
//! `piano_notes <out dir> <secs> <vel> <key>...` writes `m<key>v<vel>.f32` (raw stereo); PIANO_ROOM etc. set the rows.
use moody_dsp::fx::{Fx, piano};
use moody_dsp::midi::MidiEvent;
use std::io::Write;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 512;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = &args[1];
    let secs: f64 = args[2].parse().unwrap();
    let vel: u8 = args[3].parse().unwrap();
    std::fs::create_dir_all(out).unwrap();
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    for key in args[4..].iter().map(|k| k.parse::<u8>().unwrap()) {
        let mut fx = piano::Piano::default();
        fx.prepare(RATE, BLOCK);
        for (name, id) in [
            ("PIANO_ROOM", piano::ROOM),
            ("PIANO_HARDNESS", piano::HARDNESS),
            ("PIANO_PHANTOMS", piano::PHANTOMS),
            ("PIANO_VARIATION", piano::VARIATION),
            ("PIANO_NOISE", piano::NOISE),
            ("PIANO_STRETCH", piano::STRETCH),
            ("PIANO_SYMPATHETIC", piano::SYMPATHETIC),
        ] {
            if let Some(v) = env(name) {
                fx.set_param(id, v);
            }
        }
        let n = (secs * RATE) as usize;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut at = 0;
        while at < n {
            let len = BLOCK.min(n - at);
            let block: Vec<MidiEvent> = if at == 0 { vec![MidiEvent { frame: 0, bytes: [0x90, key, vel] }] } else { vec![] };
            fx.notes(&block, 0);
            fx.process(&mut l[at..at + len], &mut r[at..at + len]);
            at += len;
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{out}/m{key}v{vel}.f32")).unwrap());
        for (a, b) in l.iter().zip(&r) {
            f.write_all(&a.to_le_bytes()).unwrap();
            f.write_all(&b.to_le_bytes()).unwrap();
        }
    }
}
